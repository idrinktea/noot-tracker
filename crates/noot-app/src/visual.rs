//! The pictures of the visualizer modules: what the screen draws each of them from.

use crate::analysis::fft;
use crate::{App, Id};
use noot_doc::Module;
use noot_module_api::part;
use noot_module_api::picture::{oscilloscope, ridges, spectrogram, spectrum, stereo_scope, sunburst};
use std::collections::VecDeque;

pub const OSCILLOSCOPE: &str = oscilloscope::KIND;
pub const SPECTRUM: &str = spectrum::KIND;
pub const SPECTROGRAM: &str = spectrogram::KIND;
pub const STEREO_SCOPE: &str = stereo_scope::KIND;
pub const SUNBURST: &str = sunburst::KIND;
pub const RIDGES: &str = ridges::KIND;

/// The ends of a picture of frequencies, in Hz.
pub const LOWEST: f32 = 20.0;
pub const HIGHEST: f32 = 20_000.0;
/// How many levels a spectrum has between those ends: 24 to the octave.
pub const LEVELS: usize = 240;
/// How many lines a spectrogram has from its left edge to its right edge, and how many
/// levels each line has, from the low end up.
pub const LINES: usize = 256;
pub const LINE_LEVELS: usize = 128;
/// How many points a line of the ridges has.
pub const RIDGE_POINTS: usize = 96;
/// The quietest level that a picture knows, in dB.
pub const SILENT: f32 = -140.0;
/// How many seconds of the sound of a module are kept.
const KEPT_SECONDS: f32 = 2.0;
/// How many frames a line of a spectrogram is worked out from, for each position of
/// "detail". A spectrum is worked out from twice as many.
const DETAIL: [usize; 3] = [2048, 4096, 8192];
/// How many dB a ray of the sunburst is lifted for each octave above 1 kHz.
const RAY_TILT: f32 = 3.0;
/// The low end of a sound, for the pulse of the sunburst: up to this many Hz. The pulse is
/// 0 at this many dB under full level, and 1 at full level. It falls from 1 to 0 in this
/// many seconds.
const LOW_END: f32 = 150.0;
const PULSE_FROM: f32 = -36.0;
const PULSE_FALL: f32 = 0.25;

/// The frequency at a share of the way from the low end of a picture to its high end.
pub fn frequency_at(share: f32) -> f32 {
    LOWEST * (HIGHEST / LOWEST).powf(share)
}

/// How far a frequency is from the low end of a picture to its high end, as a share.
pub fn place_of(hz: f32) -> f32 {
    (hz / LOWEST).ln() / (HIGHEST / LOWEST).ln()
}

/// How loud each band of frequencies of a sound is, in dB. There are `levels` bands of the
/// same musical width, from `LOWEST` to `HIGHEST`. A steady tone at full level on both sides
/// reads 0. It is worked out from the newest `size` frames, and `size` is a power of two.
/// `tilt` dB are added for each octave above 1 kHz.
pub fn spectrum(sound: &[[f32; 2]], rate: f32, size: usize, levels: usize, tilt: f32) -> Vec<f32> {
    let newest = &sound[sound.len().saturating_sub(size)..];
    let before = size - newest.len();
    let mut sides = [[vec![0.0; size], vec![0.0; size]], [vec![0.0; size], vec![0.0; size]]];
    for (i, frame) in newest.iter().enumerate() {
        let at = before + i;
        let window = 0.5 - 0.5 * (std::f32::consts::TAU * at as f32 / size as f32).cos();
        (sides[0][0][at], sides[1][0][at]) = (frame[0] * window, frame[1] * window);
    }
    for [re, im] in &mut sides {
        fft(re, im);
    }
    // The window lets half of a tone through, and half of that is at the tone's frequency.
    let strength = |bin: usize| {
        let squares: f32 = sides.iter().map(|[re, im]| re[bin] * re[bin] + im[bin] * im[bin]).sum();
        (squares / 2.0).sqrt() * 4.0 / size as f32
    };
    let last = size / 2 - 1;
    let edge = |level: usize| frequency_at(level as f32 / levels as f32) * size as f32 / rate;
    let band = |level: usize| {
        let (low, high) = (edge(level), edge(level + 1));
        let (first, end) = ((low.ceil() as usize).min(last), (high.ceil() as usize).min(last + 1));
        // A band with no frequency of the spectrum in it is between two of them.
        let strongest = if first < end {
            (first..end).map(strength).fold(0.0, f32::max)
        } else {
            let middle = ((low + high) / 2.0).min(last as f32);
            let under = (middle.floor() as usize).min(last - 1);
            let along = middle - under as f32;
            strength(under) * (1.0 - along) + strength(under + 1) * along
        };
        let centre = frequency_at((level as f32 + 0.5) / levels as f32);
        (20.0 * strongest.log10()).max(SILENT) + tilt * (centre / 1000.0).log2()
    };
    (0..levels).map(band).collect()
}

/// Where the picture of an oscilloscope starts in a sound, in frames from the start of the
/// sound. The picture shows `shown` frames. With the trigger off it is the newest sound.
/// With a trigger, it starts where both sides together last went up, or down, through
/// `level`, between two frames: so the answer has a part of a frame. The trigger looks back
/// a tenth of a second, or as far as the picture is long. When it finds nothing, the picture
/// is the newest sound.
pub fn trace_start(sound: &[[f32; 2]], shown: usize, trigger: f32, level: f32, rate: f32) -> f32 {
    let latest = sound.len().saturating_sub(shown);
    if trigger == oscilloscope::OFF {
        return latest as f32;
    }
    let wave = |at: usize| (sound[at][0] + sound[at][1]) / 2.0;
    let through = |at: &usize| {
        let (before, here) = (wave(*at - 1), wave(*at));
        if trigger == oscilloscope::RISING { before < level && here >= level } else { before > level && here <= level }
    };
    let earliest = latest.saturating_sub(shown.max((rate / 10.0) as usize)).max(1);
    match (earliest..=latest).rev().find(through) {
        Some(at) => at as f32 - (wave(at) - level) / (wave(at) - wave(at - 1)),
        None => latest as f32,
    }
}

/// A wave as it is drawn when it has more frames than the picture has columns: for each of
/// `columns` columns, the lowest and the highest the wave is in it.
pub fn folded(wave: &[f32], columns: usize) -> Vec<[f32; 2]> {
    let column = |i: usize| {
        let (from, to) = (i * wave.len() / columns, ((i + 1) * wave.len() / columns).max(i * wave.len() / columns + 1));
        let part = &wave[from.min(wave.len() - 1)..to.min(wave.len())];
        part.iter().fold([f32::INFINITY, f32::NEG_INFINITY], |[low, high], x| [low.min(*x), high.max(*x)])
    };
    if wave.is_empty() { Vec::new() } else { (0..columns).map(column).collect() }
}

/// Where a moment of a sound is in a stereo scope: how far across and how far up, each from
/// -1 to 1. Turned, what both sides share goes up and what differs between them goes across.
/// Not turned, the left side goes across and the right side goes up.
pub fn dot_of([left, right]: [f32; 2], turned: bool) -> [f32; 2] {
    if turned { [(right - left) / 2.0, (left + right) / 2.0] } else { [left, right] }
}

/// How alike the two sides of a sound are: 1 when they are the same, 0 when they have
/// nothing in common, -1 when each is the other upside down.
pub fn correlation(sound: &[[f32; 2]]) -> f32 {
    let sum = |of: fn(&[f32; 2]) -> f32| sound.iter().map(of).sum::<f32>();
    let both = (sum(|[left, _]| left * left) * sum(|[_, right]| right * right)).sqrt();
    if both > 0.0 { sum(|[left, right]| left * right) / both } else { 0.0 }
}

/// Which side of a sound is louder: -1 when only the left sounds, 0 when both are as loud,
/// 1 when only the right sounds.
pub fn balance(sound: &[[f32; 2]]) -> f32 {
    let sum = |side: usize| sound.iter().map(|frame| frame[side] * frame[side]).sum::<f32>();
    let (left, right) = (sum(0), sum(1));
    if left + right > 0.0 { (right - left) / (left + right) } else { 0.0 }
}

/// What the screen knows of the sound of a module whose sound is drawn.
#[derive(Default)]
pub struct Picture {
    /// How many frames of the module the engine had taken in when it was last asked.
    taken: u64,
    /// The sample rate of the sound.
    pub rate: f32,
    /// The latest sound, the newest frame last: left and right.
    pub sound: Vec<[f32; 2]>,
    /// For a spectrum and for the sunburst: the level of each band as it is drawn, in dB. It
    /// falls back slowly.
    pub levels: Vec<f32>,
    /// For a spectrum that keeps its peaks: the highest level that each band had.
    pub highest: Vec<f32>,
    /// For a spectrogram and for the ridges: the lines, the newest last.
    pub lines: VecDeque<Vec<f32>>,
    /// How many frames have come in since the newest line.
    since_line: f32,
    /// What the lines of the ridges show: the position of "show" when they were made.
    shows: f32,
    /// For the sunburst: how far round the ring has turned, as a share of a turn, and how
    /// strong the low end is, from 0 to 1.
    pub turned: f32,
    pub pulse: f32,
}

impl Picture {
    /// Takes in the frames that came since the last time, for a module of this kind with
    /// these settings.
    fn take(&mut self, kind: &str, new: &[[f32; 2]], rate: f32, set: &[f32]) {
        let freeze = match kind {
            OSCILLOSCOPE => oscilloscope::FREEZE,
            SPECTRUM => spectrum::FREEZE,
            SPECTROGRAM => spectrogram::FREEZE,
            STEREO_SCOPE => stereo_scope::FREEZE,
            _ => usize::MAX,
        };
        if new.is_empty() || set.get(freeze).is_some_and(|freeze| *freeze >= 0.5) {
            return;
        }
        self.rate = rate;
        self.sound.extend_from_slice(new);
        let most = (KEPT_SECONDS * rate) as usize;
        self.sound.drain(..self.sound.len().saturating_sub(most));
        let seconds = new.len() as f32 / rate;
        let detail = |param: usize| DETAIL[(set[param].round() as usize).min(DETAIL.len() - 1)];
        match kind {
            SPECTRUM => {
                let now = spectrum(&self.sound, rate, 2 * detail(spectrum::DETAIL), LEVELS, set[spectrum::TILT]);
                self.fall_to(&now, set[spectrum::FALL] * seconds);
                if set[spectrum::PEAKS] < 0.5 {
                    self.highest.clear();
                } else if self.highest.len() != now.len() {
                    self.highest = now;
                } else {
                    self.highest.iter_mut().zip(&now).for_each(|(highest, now)| *highest = highest.max(*now));
                }
            }
            SPECTROGRAM => {
                let (size, every) =
                    (detail(spectrogram::DETAIL), set[spectrogram::TIME] / 1000.0 * rate / LINES as f32);
                self.add_lines(new.len(), every, LINES, |sound| spectrum(sound, rate, size, LINE_LEVELS, 0.0));
            }
            SUNBURST => {
                let rays = set[sunburst::RAYS].round().max(1.0) as usize;
                let mut now = spectrum(&self.sound, rate, DETAIL[1], rays, 0.0);
                let centre = |ray: usize| frequency_at((ray as f32 + 0.5) / rays as f32);
                let low = now.iter().enumerate().filter(|(ray, _)| centre(*ray) <= LOW_END).map(|(_, level)| *level);
                let low = (1.0 - low.fold(SILENT, f32::max) / PULSE_FROM).clamp(0.0, 1.0);
                self.pulse = low.max(self.pulse - seconds / PULSE_FALL);
                now.iter_mut().enumerate().for_each(|(ray, level)| *level += RAY_TILT * (centre(ray) / 1000.0).log2());
                self.fall_to(&now, set[sunburst::FALL] * seconds);
                self.turned = (self.turned + set[sunburst::RATE] * seconds).fract();
            }
            RIDGES => {
                let shows = set[ridges::SHOW].round();
                if shows != self.shows {
                    (self.shows, self.lines) = (shows, VecDeque::new());
                }
                let lines = set[ridges::LINES].round().max(1.0) as usize;
                let every = set[ridges::TIME] / 1000.0 * rate / lines as f32;
                self.add_lines(new.len(), every, lines, |sound| match shows {
                    ridges::WAVE => {
                        // Four of the picture's points to a frame, from where the wave goes up.
                        let shown = (4 * RIDGE_POINTS).min(sound.len());
                        let start = trace_start(sound, shown, oscilloscope::RISING, 0.0, rate) as usize;
                        let wave: Vec<f32> = sound[start..start + shown].iter().map(|[l, r]| (l + r) / 2.0).collect();
                        folded(&wave, RIDGE_POINTS).into_iter().map(|[low, high]| (low + high) / 2.0).collect()
                    }
                    _ => spectrum(sound, rate, DETAIL[0], RIDGE_POINTS, RAY_TILT),
                });
            }
            _ => {}
        }
    }

    /// The levels go up to what they are now at once, and fall back by no more than `fall` dB.
    fn fall_to(&mut self, now: &[f32], fall: f32) {
        if self.levels.len() != now.len() {
            self.levels = now.to_vec();
        }
        self.levels.iter_mut().zip(now).for_each(|(level, now)| *level = now.max(*level - fall));
    }

    /// Adds the lines that are due: one for each `every` frames. `new` frames came in. A line
    /// is made from the sound as it was when the line was due. No more than `most` are kept.
    fn add_lines(&mut self, new: usize, every: f32, most: usize, line: impl Fn(&[[f32; 2]]) -> Vec<f32>) {
        let every = every.max(1.0);
        self.since_line += new as f32;
        while self.since_line >= every {
            self.since_line -= every;
            let then = self.sound.len().saturating_sub(self.since_line as usize);
            self.lines.push_back(line(&self.sound[..then]));
        }
        while self.lines.len() > most {
            self.lines.pop_front();
        }
    }
}

impl App {
    /// The picture of a module whose sound is drawn. None for a module that has no picture,
    /// and until its first sound.
    pub fn picture(&self, module: Id) -> Option<&Picture> {
        self.pictures.get(&module)
    }

    /// True for a module whose sound is drawn: its box shows the picture, and can be made larger.
    pub fn has_picture(&self, kind: &str) -> bool {
        self.view_parts(kind).iter().any(|part| part.kind == part::PICTURE)
    }

    /// What a module whose sound is drawn was given for each of its settings in the last
    /// chunk: a modulator can move a setting, and a time can be held in beats.
    pub fn picture_settings(&self, module: &Module) -> Vec<f32> {
        let params = self.descriptor(&module.kind).map_or(&[][..], |d| d.params.as_slice());
        let set = |param: usize| module.params.get(param).copied().unwrap_or(params[param].default);
        (0..params.len()).map(|param| self.engine.value(module.id, param).unwrap_or(set(param))).collect()
    }

    /// Takes in the sound that has gone through each module whose sound is drawn.
    pub(crate) fn follow_pictures(&mut self) {
        let rate = self.settings.audio.rate as f32;
        let mut new = Vec::new();
        let drawn = self.doc.modules.iter().filter(|module| self.has_picture(&module.kind));
        for module in drawn.cloned().collect::<Vec<_>>() {
            let set = self.picture_settings(&module);
            let picture = self.pictures.entry(module.id).or_default();
            new.clear();
            picture.taken = self.engine.seen(module.id, picture.taken, &mut new);
            picture.take(&module.kind, &new, rate, &set);
        }
        let doc = &self.doc;
        self.pictures.retain(|id, _| doc.module(*id).is_some());
    }
}
