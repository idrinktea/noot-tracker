//! The tempo of a sample, its beats and its bars, and what the sample editor snaps to.

use crate::App;
use crate::beats::{Found, steady};
use crate::files::Done;
use crate::sample::{crossing_near, put};
use noot_doc::{Grid, SampleRef};
use std::sync::Arc;
use std::time::Instant;

/// What the ends of a selection, a slice marker that is dragged and the place for a paste
/// snap to in the sample editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapTo {
    Off,
    /// Where the wave crosses zero, so that a cut there does not click.
    Zero,
    /// The hits that were found in the sound.
    Hits,
    Beats,
    Bars,
    /// The slice markers.
    Markers,
}

/// Each snap with its name, in the order of the chooser.
pub const SNAPS: [(SnapTo, &str); 6] = [
    (SnapTo::Off, "Off"),
    (SnapTo::Zero, "Zero crossing"),
    (SnapTo::Hits, "Hits"),
    (SnapTo::Beats, "Beats"),
    (SnapTo::Bars, "Bars"),
    (SnapTo::Markers, "Markers"),
];

/// The slowest and the fastest tempo a sample can have, in beats a minute.
const TEMPOS: (f64, f64) = (20.0, 400.0);

/// A grid after an edit of its sound. `moved` says where each place of the old sound is in
/// the new one. The beat that is left nearest to the first beat of bar 1, a first beat of a
/// bar before any other, is the first beat of bar 1 from then on.
pub(crate) fn moved_grid(grid: &Grid, rate: f64, frames: usize, moved: impl Fn(usize) -> Option<usize>) -> Grid {
    let lines = grid.lines(rate, frames);
    let left = lines.iter().filter_map(|(number, at)| Some((*number, moved(*at)? as u32)));
    let first = left.min_by_key(|(number, _)| (number.rem_euclid(grid.beats.max(1) as i64) != 0, number.abs()));
    let found: Vec<u32> = grid.found.iter().filter_map(|at| moved(*at as usize)).map(|at| at as u32).collect();
    Grid { first: first.map_or(0, |(_, at)| at), found, ..grid.clone() }
}

impl App {
    /// The grid of the sample in the editor.
    pub fn sample_grid(&self) -> Option<&Grid> {
        self.sample_in_editor()?.0.grid.as_ref()
    }

    /// Where a place of the sample in the editor goes when the snap takes it: no further than
    /// the start and the end of the sample.
    pub(crate) fn snapped(&self, frame: usize) -> usize {
        let (Some(view), Some((wanted, sound))) = (&self.view.sample, self.sample_in_editor()) else { return frame };
        let frame = frame.min(sound.frames());
        if view.snap_held {
            return frame;
        }
        // The nearest of these places, and of the two ends of the sample.
        let nearest = |places: &mut dyn Iterator<Item = usize>| {
            places.chain([0, sound.frames()]).min_by_key(|at| at.abs_diff(frame)).unwrap_or(frame)
        };
        let lines = |every: i64| {
            let lines = wanted.grid.as_ref().map(|grid| grid.lines(sound.rate, sound.frames())).unwrap_or_default();
            lines.into_iter().filter(move |(number, _)| number.rem_euclid(every) == 0).map(|(_, at)| at)
        };
        let beats = wanted.grid.as_ref().map_or(1, |grid| grid.beats.max(1)) as i64;
        match view.snap {
            SnapTo::Off => frame,
            SnapTo::Zero => crossing_near(sound, frame),
            SnapTo::Hits => match self.hits.get(&wanted.hash) {
                Some(hits) => nearest(&mut hits.iter().map(|(at, _)| *at as usize)),
                // They are still being looked for.
                None => frame,
            },
            // A sample with no tempo has no beats to snap to.
            SnapTo::Beats | SnapTo::Bars if wanted.grid.is_none() => frame,
            SnapTo::Beats => nearest(&mut lines(1)),
            SnapTo::Bars => nearest(&mut lines(beats)),
            SnapTo::Markers => nearest(&mut wanted.slices.iter().map(|at| *at as usize)),
        }
    }

    fn set_grid(&mut self, label: &str, done: bool, grid: Option<Grid>) {
        let (Some(place), Some((wanted, _))) =
            (self.view.sample.as_ref().map(|view| view.place), self.sample_in_editor())
        else {
            return;
        };
        let sample = SampleRef { grid, ..wanted.clone() };
        self.drag(label.into(), done, |e| put(e, place, sample));
    }

    /// Gives the sample in the editor a tempo, in beats a minute. Its grid is steady from then
    /// on. A tempo of 0 takes the tempo and the grid off the sample. `done` is false while a
    /// drag of the value goes on.
    pub(crate) fn set_sample_tempo(&mut self, tempo: f64, done: bool) {
        let Some((wanted, _)) = self.sample_in_editor() else { return };
        if tempo <= 0.0 {
            if wanted.grid.is_some() {
                self.set_grid("Take the tempo off the sample", true, None);
            }
            return;
        }
        let tempo = tempo.clamp(TEMPOS.0, TEMPOS.1);
        let grid = match &wanted.grid {
            Some(grid) => Grid { tempo, found: Vec::new(), ..grid.clone() },
            // Bar 1 starts where the sample starts, and a bar is as long as one of the song.
            None => Grid { tempo, first: 0, beats: self.doc.time_signature.0.max(1), found: Vec::new() },
        };
        self.set_grid("Set tempo of sample", done, Some(grid));
    }

    /// Doubles or halves the tempo of the sample in the editor. A grid that follows the beats
    /// gets a beat between every two, or loses every second one.
    pub(crate) fn scale_sample_tempo(&mut self, double: bool) {
        let Some(grid) = self.sample_grid().cloned() else {
            self.status = "Give the sample a tempo first".into();
            return;
        };
        let tempo = if double { grid.tempo * 2.0 } else { grid.tempo / 2.0 };
        if !(TEMPOS.0..=TEMPOS.1).contains(&tempo) {
            self.status = format!("A tempo is from {} to {} beats a minute", TEMPOS.0, TEMPOS.1);
            return;
        }
        // The beat that is the first beat of bar 1 stays a beat.
        let zero = grid.found.iter().position(|at| *at >= grid.first).unwrap_or(0);
        let found: Vec<u32> = match double {
            true => {
                let between = grid.found.windows(2).flat_map(|pair| [pair[0], pair[0] + (pair[1] - pair[0]) / 2]);
                between.chain(grid.found.last().copied()).collect()
            }
            false => grid.found.iter().skip(zero % 2).step_by(2).copied().collect(),
        };
        let label = if double { "Double the tempo of the sample" } else { "Halve the tempo of the sample" };
        self.set_grid(label, true, Some(Grid { tempo, found, ..grid }));
    }

    /// One tap of a run of taps on the beat, which set the tempo of the sample in the editor.
    pub fn tap_sample_tempo(&mut self, at: Instant) {
        if self.sample_in_editor().is_none() {
            return;
        }
        match self.tapped(at) {
            Some(tempo) => {
                // All the taps of a run are one step of undo.
                self.set_sample_tempo(tempo, false);
                self.status = format!("Tapped {tempo} beats a minute for the sample");
            }
            None => self.status = "Tap again, on the beat, to set the tempo of the sample".into(),
        }
    }

    /// Sets the tempo of the sample in the editor from its selection, which is this many bars
    /// long. A bar line is at the start of the selection. The bars keep their numbers when
    /// the sample had a tempo before.
    pub(crate) fn sample_tempo_from_bars(&mut self, bars: u32) {
        let (Some(view), Some((wanted, sound))) = (&self.view.sample, self.sample_in_editor()) else { return };
        let (a, b) = view.selection;
        if a >= b || bars == 0 {
            self.status = "Select a whole number of bars of the sample first".into();
            return;
        }
        let beats = wanted.grid.as_ref().map_or(self.doc.time_signature.0, |grid| grid.beats).max(1);
        let bar = (b - a) as f64 / bars as f64;
        let tempo = 60.0 * sound.rate * beats as f64 / bar;
        if !(TEMPOS.0..=TEMPOS.1).contains(&tempo) {
            self.status = format!("That is {tempo:.0} beats a minute. A tempo is from {} to {}", TEMPOS.0, TEMPOS.1);
            return;
        }
        // How many bars before the selection bar 1 was, and no more of them than there is room for.
        let before = wanted.grid.as_ref().map_or(0.0, |grid| {
            let was = sound.rate * 60.0 / grid.tempo * grid.beats.max(1) as f64;
            ((a as f64 - grid.first as f64) / was).round().max(0.0)
        });
        let first = (a as f64 - before.min((a as f64 / bar).floor()) * bar).round() as u32;
        let label = format!("Set tempo of sample from {}", crate::counted(bars as usize, "bar"));
        self.set_grid(&label, true, Some(Grid { tempo, first, beats, found: Vec::new() }));
        self.status = format!("The sample is at {tempo:.2} beats a minute");
    }

    /// Makes the place of the cursor the first beat of bar 1 of the sample in the editor. A
    /// steady grid moves so that it has a beat there. In a grid that follows the beats, it is
    /// the beat nearest to the cursor.
    pub(crate) fn set_sample_bar_one(&mut self) {
        let (Some(view), Some(grid)) = (&self.view.sample, self.sample_grid().cloned()) else {
            self.status = "Give the sample a tempo first".into();
            return;
        };
        let at = view.selection.0 as u32;
        let first = grid.found.iter().copied().min_by_key(|beat| beat.abs_diff(at)).unwrap_or(at);
        self.set_grid("Set bar 1 of sample", true, Some(Grid { first, ..grid }));
    }

    /// How many beats a bar of the sample in the editor has.
    pub(crate) fn set_sample_beats(&mut self, beats: u32) {
        let Some(grid) = self.sample_grid().cloned() else {
            self.status = "Give the sample a tempo first".into();
            return;
        };
        let beats = beats.clamp(1, 16);
        if beats != grid.beats {
            self.set_grid("Set beats in a bar of sample", true, Some(Grid { beats, ..grid }));
        }
    }

    /// The hits that were found in the sample in the editor: the frame of each, and how strong
    /// it is from 0 to 1. None until they were looked for.
    pub fn sample_hits(&self) -> Option<&Arc<Vec<(u32, f32)>>> {
        self.hits.get(&self.sample_in_editor()?.0.hash)
    }

    /// Whether the tempo of a sample is being looked for.
    pub fn detecting(&self) -> bool {
        self.detecting.as_ref().is_some_and(|(_, tempo, _)| *tempo)
    }

    /// Looks for the hits and the beats of the sample in the editor, on another thread.
    /// With `tempo`, the sample gets the tempo and the beats that are found. They are those
    /// of the selection, when there is one, and of the stem that is ticked alone, when there
    /// is one: the drums of a song say where its beats are. The hits are always those of the
    /// whole sample.
    pub(crate) fn detect_beats(&mut self, tempo: bool) {
        let Some((wanted, sound)) = self.sample_in_editor() else { return };
        let (hash, name, sound, session) = (wanted.hash.clone(), wanted.name.clone(), sound.clone(), self.session);
        let view = self.view.sample.as_ref().filter(|_| tempo);
        let stems = self.stems_in_editor();
        let ticked: Vec<usize> = view.map_or(Vec::new(), |view| {
            (0..=stems.len()).filter(|lane| view.lanes.get(*lane).is_some_and(|lane| lane.tick)).collect()
        });
        let stem = match ticked[..] {
            [lane] if lane > 0 => {
                self.samples.get(&stems[lane - 1].hash).map(|sound| (stems[lane - 1].name.clone(), sound.clone()))
            }
            _ => None,
        };
        let part = view.map(|view| view.selection).filter(|(from, to)| from < to);
        let from = match (&part, &stem) {
            (None, None) => String::new(),
            (Some(_), None) => ", from the selection".into(),
            (None, Some((lane, _))) => format!(", from the lane {lane}"),
            (Some(_), Some((lane, _))) => format!(", from the selection of the lane {lane}"),
        };
        self.detecting = Some((hash.clone(), tempo, from));
        if tempo {
            self.status = format!("Looking for the beats of {name}");
        }
        self.job(move || {
            let mut found = crate::beats::find(&sound);
            if part.is_some() || stem.is_some() {
                let of = stem.as_ref().map_or(&sound, |(_, stem)| stem);
                let (from, to) = part.unwrap_or((0, of.frames()));
                let (from, to) = (from.min(of.frames()), to.min(of.frames()));
                let inside = crate::beats::find(&crate::sample::part_of(of, from..to));
                found.tempo = inside.tempo;
                found.beats = inside.beats.into_iter().map(|(at, on_a_hit)| (at + from as u32, on_a_hit)).collect();
            }
            Done::Beats { session, found, hash }
        });
    }

    pub(crate) fn stop_detect(&mut self) {
        if self.detecting.take().is_some_and(|(_, tempo, _)| tempo) {
            self.status = "Stopped looking for the beats".into();
        }
    }

    /// The snap to hits needs the hits of the sample in the editor: looks for them, if they
    /// are not known and are not being looked for.
    pub(crate) fn find_hits_to_snap_to(&mut self) {
        let snaps = self.view.sample.as_ref().is_some_and(|view| view.snap == SnapTo::Hits);
        let known = self.sample_in_editor().is_none_or(|(wanted, _)| self.hits.contains_key(&wanted.hash));
        if snaps && !known && self.detecting.is_none() {
            self.detect_beats(false);
        }
    }

    /// Takes in what was found in a sound.
    pub(crate) fn found_beats(&mut self, hash: String, mut found: Found) {
        self.hits.insert(hash.clone(), Arc::new(std::mem::take(&mut found.hits)));
        // It was stopped, or it is the answer to an older question.
        let Some((_, tempo, from)) = self.detecting.take_if(|(wanted, ..)| *wanted == hash) else { return };
        // The sound in the editor can be another one by now.
        self.find_hits_to_snap_to();
        let Some((wanted, sound)) = self.sample_in_editor().filter(|(wanted, _)| tempo && wanted.hash == hash) else {
            return;
        };
        let (Some(tempo), true) = (found.tempo, found.beats.len() >= 2) else {
            self.status =
                "No beat was found in the sample. Select a number of bars, and set the tempo from them".into();
            return;
        };
        let beats = wanted.grid.as_ref().map_or(self.doc.time_signature.0, |grid| grid.beats).max(1);
        let count = found.beats.len();
        let (grid, how) = match steady(&found, sound.rate) {
            Some((first, length)) => {
                // The first beat that was found is the first beat of bar 1.
                let first = first.max(0.0).round() as u32;
                (Grid { tempo: 60.0 * sound.rate / length, first, beats, found: Vec::new() }, "steady".to_string())
            }
            None => {
                let found: Vec<u32> = found.beats.iter().map(|(at, _)| *at).collect();
                let grid = Grid { tempo, first: found[0], beats, found };
                (grid, "the grid follows the beats, because the tempo moves".to_string())
            }
        };
        let says = format!("Found {:.2} beats a minute and {count} beats{from}: {how}", grid.tempo);
        self.set_grid("Detect tempo of sample", true, Some(grid));
        self.status = says;
    }

    /// Makes the grid of the sample in the editor steady: the steady row of beats that is
    /// nearest to its beats. Or lets it follow its beats, each of which can then be moved.
    pub(crate) fn set_sample_grid_steady(&mut self, be_steady: bool) {
        let (Some(grid), Some((_, sound))) = (self.sample_grid().cloned(), self.sample_in_editor()) else {
            self.status = "Give the sample a tempo first".into();
            return;
        };
        if be_steady == grid.found.is_empty() {
            return;
        }
        let (rate, frames) = (sound.rate, sound.frames());
        let new = match be_steady {
            true => {
                // The straight row through the beats, however far each beat is from it.
                let row = crate::beats::line(grid.found.iter().enumerate().map(|(n, at)| (n as f64, *at as f64)));
                let (first, length) = row.unwrap_or((grid.first as f64, rate * 60.0 / grid.tempo));
                // The beat of that row that is nearest to the first beat of bar 1 is that beat.
                let beat = ((grid.first as f64 - first) / length).round();
                let first = (first + beat * length).max(0.0).round() as u32;
                Grid { tempo: 60.0 * rate / length, first, found: Vec::new(), ..grid }
            }
            false => Grid { found: grid.lines(rate, frames).into_iter().map(|(_, at)| at as u32).collect(), ..grid },
        };
        let label = if be_steady { "Make grid of sample steady" } else { "Let grid of sample follow its beats" };
        self.set_grid(label, true, Some(new));
    }

    /// Moves one beat of a grid that follows its beats, no further than the beats beside it.
    pub(crate) fn move_sample_beat(&mut self, beat: usize, to: usize, done: bool) {
        let (Some(mut grid), Some(frames)) =
            (self.sample_grid().cloned(), self.sample_in_editor().map(|(_, sound)| sound.frames() as u32))
        else {
            return;
        };
        let Some(was) = grid.found.get(beat).copied() else { return };
        let after = beat.checked_sub(1).map_or(0, |before| grid.found[before] + 1);
        let before = grid.found.get(beat + 1).map_or(frames, |next| next - 1);
        if after > before {
            return;
        }
        // A beat goes to a hit when the snap is to hits. It never snaps to the beats.
        let to =
            if self.view.sample.as_ref().is_some_and(|view| view.snap == SnapTo::Hits) { self.snapped(to) } else { to };
        grid.found[beat] = (to as u32).clamp(after, before);
        // The first beat of bar 1 moves with its beat.
        if grid.first == was {
            grid.first = grid.found[beat];
        }
        self.set_grid("Move beat of sample", done, Some(grid));
    }

    /// Puts a slice marker at each beat of the sample in the editor, or at every `every`-th
    /// beat or bar. With a selection, the markers go into the selection, counted from its
    /// start, and its two ends get a marker too: the markers outside it stay. With nothing
    /// selected, the markers go into all of the sample, counted from bar 1.
    pub(crate) fn slice_by_grid(&mut self, every: u32, bars: bool) {
        let (Some(view), Some((wanted, sound))) = (&self.view.sample, self.sample_in_editor()) else { return };
        let Some(grid) = &wanted.grid else {
            self.status = "Give the sample a tempo first".into();
            return;
        };
        let frames = sound.frames();
        let (every, unit) = (every.max(1), if bars { "bar" } else { "beat" });
        let step = (every * if bars { grid.beats.max(1) } else { 1 }) as i64;
        let (from, to) = match view.selection {
            (a, b) if a < b => (a, b),
            _ => (0, frames),
        };
        let lines = grid.lines(sound.rate, frames);
        let inside = |at: usize| at > from && at < to;
        let first = if (from, to) == (0, frames) {
            0
        } else {
            lines.iter().find(|(_, at)| *at >= from).map_or(0, |line| line.0)
        };
        let at_lines = lines.iter().filter(|(number, at)| inside(*at) && (number - first).rem_euclid(step) == 0);
        let mut markers: Vec<u32> = at_lines.map(|(_, at)| *at as u32).collect();
        markers.extend(wanted.slices.iter().filter(|at| !(from..=to).contains(&(**at as usize))));
        markers.extend([from as u32, to as u32]);
        let label = match every {
            1 => format!("Slice at each {unit}"),
            _ => format!("Slice every {every} {unit}s"),
        };
        self.set_slices(label, true, markers);
    }

    /// Sets the tempo of the song to that of the sample in the editor.
    pub(crate) fn song_to_sample_tempo(&mut self) {
        let Some((tempo, sample)) =
            self.sample_in_editor().and_then(|(wanted, _)| Some((wanted.grid.as_ref()?.tempo, wanted.name.clone())))
        else {
            self.status = "Give the sample a tempo first".into();
            return;
        };
        let name = self.doc.name.clone();
        let label = format!("Set tempo of song to that of {sample}");
        if self.edit(&label, |e| {
            e.set_project(&name, tempo);
            Ok(())
        }) {
            self.status = format!("The song is at {tempo:.2} beats a minute");
        }
    }
}
