//! The tempo of a sample, its beats and its bars, and what the sample editor snaps to.

use crate::App;
use crate::sample::{crossing_near, put};
use noot_doc::{Grid, SampleRef};
use std::time::Instant;

/// What the ends of a selection, a slice marker that is dragged and the place for a paste
/// snap to in the sample editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapTo {
    Off,
    /// Where the wave crosses zero, so that a cut there does not click.
    Zero,
    Beats,
    Bars,
    /// The slice markers.
    Markers,
}

/// Each snap with its name, in the order of the chooser.
pub const SNAPS: [(SnapTo, &str); 5] = [
    (SnapTo::Off, "Off"),
    (SnapTo::Zero, "Zero crossing"),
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
