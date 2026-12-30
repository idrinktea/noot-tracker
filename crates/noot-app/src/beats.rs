//! Finds the hits, the tempo and the beats of a recording.
//!
//! A hit is where the spectrum of the sound changes fast. The tempo is the spacing at which
//! the hits repeat most. The beats are the row of places, that far apart, that fits the hits
//! best (Ellis, "Beat Tracking by Dynamic Programming", 2007).

use crate::analysis::fft;
use noot_core::Sample;

/// What was found in a sound.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// Each hit: its frame, and how strong it is, from 0 to 1.
    pub hits: Vec<(u32, f32)>,
    /// Beats a minute. None when nothing in the sound repeats as a beat does.
    pub tempo: Option<f64>,
    /// Each beat: its frame, and whether it is on a hit. A beat on a hit is where the hit
    /// starts, to a millisecond. Where another beat is, is known to a hop or two only.
    pub beats: Vec<(u32, bool)>,
    /// How many frames of the sound a hop is.
    pub hop: f64,
}

/// The sound is looked at about this many times a second.
const LOOKS: f64 = 11_025.0;
/// How many of those frames one spectrum is made from, and how far it is from one spectrum
/// to the next: 6 ms or a little less.
const WINDOW: usize = 512;
const HOP: usize = 64;
/// How many hops before its middle, and after it, a spectrum sees the sound.
const HALF: f64 = (WINDOW / HOP / 2) as f64;
/// Two hits are never closer together than this, in seconds.
const HIT_GAP: f64 = 0.05;
/// A hit is at least this much of the strongest hit.
const LEAST: f32 = 0.08;
/// The slowest and the fastest tempo that is looked for, in beats a minute.
const TEMPOS: (f64, f64) = (50.0, 210.0);
/// How much the row of beats keeps to the tempo, against how much it goes to the hits.
const TIGHT: f32 = 100.0;
/// A beat this near to its place in a steady row, in seconds, is in the row.
pub const STEADY: f64 = 0.010;

/// How fast the spectrum of the sound changes, at each hop: the sum of what each part of the
/// spectrum grew by since the hop before. Returns it with how many frames of the sound a hop is.
fn flux(sample: &Sample) -> (Vec<f32>, f64) {
    let frames = sample.frames();
    let channels = sample.channels.max(1) as usize;
    // One channel, with fewer frames: each is the mean of a run of the frames of the sound.
    let run = ((sample.rate / LOOKS).round() as usize).max(1);
    let level = |frame: usize| (0..channels).map(|side| sample.data[side * frames + frame]).sum::<f32>();
    let scale = 1.0 / (run * channels) as f32;
    let mono: Vec<f32> = (0..frames / run).map(|n| (n * run..(n + 1) * run).map(level).sum::<f32>() * scale).collect();
    let bell: Vec<f32> =
        (0..WINDOW).map(|n| 0.5 - 0.5 * (std::f32::consts::TAU * n as f32 / WINDOW as f32).cos()).collect();
    // The spectrum in parts that get wider as the pitch goes up, as the ear hears it: a bass
    // drum, which is in a few low parts, counts as much as a cymbal. Each is from one edge to
    // the next.
    let mut edges = vec![1usize];
    while let Some(last) = edges.last().copied().filter(|last| *last < WINDOW / 2) {
        edges.push(((last as f32 * 1.2).round() as usize).max(last + 1).min(WINDOW / 2));
    }
    let mut before = vec![0f32; edges.len() - 1];
    let mut changes = Vec::with_capacity(mono.len() / HOP + 1);
    let (mut re, mut im) = (vec![0f32; WINDOW], vec![0f32; WINDOW]);
    // Each spectrum has its middle at a whole number of hops.
    for hop in 0..=mono.len() / HOP {
        for n in 0..WINDOW {
            let at = (hop * HOP + n).checked_sub(WINDOW / 2).filter(|at| *at < mono.len());
            (re[n], im[n]) = (at.map_or(0.0, |at| mono[at] * bell[n]), 0.0);
        }
        fft(&mut re, &mut im);
        let mut change = 0.0;
        for (part, was) in before.iter_mut().enumerate() {
            let power: f32 = (edges[part]..edges[part + 1]).map(|bin| re[bin] * re[bin] + im[bin] * im[bin]).sum();
            // 1 is a tone at the full level. The ear hears a level by how many times louder it
            // is, and a sound far under the others is no hit.
            let now = (1.0 + 100.0 * power.sqrt() / (WINDOW as f32 / 4.0)).ln();
            change += (now - *was).max(0.0);
            *was = now;
        }
        changes.push(change);
    }
    (changes, (run * HOP) as f64)
}

/// What stands out of the changes: each less the mean of the half second round it, and
/// nothing under 0. The strongest is 1.
fn outline(changes: &[f32], hops_a_second: f64) -> Vec<f32> {
    let around = (0.25 * hops_a_second) as usize;
    let mut sums = vec![0f64; changes.len() + 1];
    for (n, change) in changes.iter().enumerate() {
        sums[n + 1] = sums[n] + *change as f64;
    }
    let mean = |n: usize| {
        let (from, to) = (n.saturating_sub(around), (n + around + 1).min(changes.len()));
        ((sums[to] - sums[from]) / (to - from) as f64) as f32
    };
    let mut out: Vec<f32> = changes.iter().enumerate().map(|(n, change)| (change - mean(n)).max(0.0)).collect();
    let most = out.iter().copied().fold(0.0, f32::max);
    if most > 0.0 {
        out.iter_mut().for_each(|value| *value /= most);
    }
    out
}

/// How many hops the hits repeat at most: the length of a beat. None for a sound with no hits.
fn beat_length(outline: &[f32], hops_a_second: f64) -> Option<f64> {
    let (shortest, longest) =
        ((60.0 / TEMPOS.1 * hops_a_second) as usize, (60.0 / TEMPOS.0 * hops_a_second).ceil() as usize);
    if outline.len() < 4 * shortest.max(1) {
        return None;
    }
    // A beat is seldom a whole number of hops long. The outline is made less sharp, so that
    // a hit still fits the hit a beat on when that one is half a hop off.
    let bell: Vec<f32> = (-4..=4).map(|n| (-0.5 * (n as f32 / 1.5).powi(2)).exp()).collect();
    let soft: Vec<f32> = (0..outline.len())
        .map(|n| {
            (0..bell.len())
                .map(|k| (n + k).checked_sub(4).and_then(|at| outline.get(at)).map_or(0.0, |v| v * bell[k]))
                .sum()
        })
        .collect();
    let outline = &soft[..];
    // How well the outline fits itself when it is moved along by this many hops. The mean is
    // taken off first: a hiss, which changes all the time, fits itself nowhere.
    let mean = outline.iter().sum::<f32>() / outline.len() as f32;
    let fit = |by: usize| -> f64 {
        if by >= outline.len() {
            return 0.0;
        }
        let sum: f64 = outline.iter().zip(&outline[by..]).map(|(a, b)| ((*a - mean) * (*b - mean)) as f64).sum();
        sum / (outline.len() - by) as f64
    };
    let fits: Vec<f64> = (0..=2 * longest + 1).map(fit).collect();
    if fits[0] <= 0.0 {
        return None;
    }
    // A beat of half a second is the most likely, and one of an octave more or less is still
    // likely. A sound that fits at a length fits at twice that length too: that counts for it.
    let likely = |by: usize| (-0.5 * ((by as f64 / hops_a_second / 0.5).log2() / 1.0).powi(2)).exp();
    let score = |by: usize| likely(by) * (fits[by] + 0.5 * fits[2 * by] + 0.25 * (fits[2 * by - 1] + fits[2 * by + 1]));
    let best = (shortest.max(1)..=longest).max_by(|a, b| score(*a).total_cmp(&score(*b)))?;
    // Nothing repeats in a sound that fits itself that little when it is moved along.
    if fits[best] < 0.1 * fits[0] {
        return None;
    }
    // Between the hops: the top of the curve through the best length and the two beside it.
    let (under, top, over) = (fits[best - 1], fits[best], fits[best + 1]);
    let bend = under - 2.0 * top + over;
    let off = if bend < 0.0 { (0.5 * (under - over) / bend).clamp(-0.5, 0.5) } else { 0.0 };
    Some(best as f64 + off)
}

/// The row of beats, each about `length` hops after the one before, that goes through the
/// most of what stands out. Returned as hops.
fn row_of_beats(outline: &[f32], length: f64) -> Vec<usize> {
    let count = outline.len();
    // What stands out, less sharp: a beat that is a hop early or late still counts.
    let wide = (length / 32.0).max(1.0);
    let reach = (3.0 * wide).ceil() as isize;
    let bell: Vec<f32> = (-reach..=reach).map(|n| (-0.5 * (n as f64 / wide).powi(2)).exp() as f32).collect();
    let soft: Vec<f32> = (0..count as isize)
        .map(|n| {
            let at = |k: isize| outline.get((n + k - reach) as usize).copied().unwrap_or(0.0);
            (0..bell.len() as isize).filter(|k| n + k - reach >= 0).map(|k| at(k) * bell[k as usize]).sum()
        })
        .collect();
    let mean = soft.iter().sum::<f32>() / count.max(1) as f32;
    let spread = (soft.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / count.max(1) as f32).sqrt().max(1e-9);
    let local: Vec<f32> = soft.iter().map(|v| v / spread).collect();
    // The beat before is from half a beat to two beats back. It costs more the further it is
    // from one beat back.
    let (near, far) = ((length / 2.0).round().max(1.0) as usize, (2.0 * length).round() as usize);
    let cost: Vec<f32> = (near..=far).map(|back| -TIGHT * ((back as f64 / length).ln() as f32).powi(2)).collect();
    let mut score = vec![0f32; count];
    let mut link: Vec<Option<usize>> = vec![None; count];
    let loud = 0.01 * local.iter().copied().fold(0.0, f32::max);
    let mut started = false;
    for n in 0..count {
        let best = (near..=far.min(n))
            .map(|back| (score[n - back] + cost[back - near], n - back))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        // The row starts at the first thing that stands out.
        started |= local[n] > loud;
        match best.filter(|_| started) {
            Some((before, from)) => (score[n], link[n]) = (local[n] + before, Some(from)),
            None => score[n] = local[n],
        }
    }
    // The row ends at the best place of the last beat of the sound.
    let tail = count.saturating_sub(length.round() as usize);
    let Some(mut at) = (tail..count).max_by(|a, b| score[*a].total_cmp(&score[*b])) else { return Vec::new() };
    let mut row = vec![at];
    while let Some(before) = link[at] {
        row.push(before);
        at = before;
    }
    row.reverse();
    // As the row starts at the first thing that stands out, it ends at the last.
    while row.last().is_some_and(|at| local[*at] <= loud) {
        row.pop();
    }
    row
}

/// The hits of a sound: where what stands out is at its most, for a moment. Each is the hop,
/// and how strong the hit is: the strongest is 1.
fn hits_of(outline: &[f32], hops_a_second: f64) -> Vec<(usize, f32)> {
    let gap = (HIT_GAP * hops_a_second).ceil() as usize;
    let at = |n: usize| outline.get(n).copied().unwrap_or(0.0);
    let before = |n: usize| n.checked_sub(1).map_or(0.0, at);
    // A hit is seen in more hops than one: its strength is that of its hop and of the two
    // on each side of it.
    let strength = |n: usize| (n.saturating_sub(2)..=n + 2).map(at).sum::<f32>();
    // A sound can start with a hit, and end with one.
    let tops: Vec<usize> = (0..outline.len()).filter(|n| at(*n) > before(*n) && at(*n) >= at(n + 1)).collect();
    let most = tops.iter().map(|n| strength(*n)).fold(f32::MIN_POSITIVE, f32::max);
    let mut hits: Vec<(usize, f32)> = Vec::new();
    for (n, strong) in tops.into_iter().map(|n| (n, strength(n) / most)).filter(|(_, strong)| *strong >= LEAST) {
        match hits.last_mut() {
            // Of two that are too close together, the stronger one is the hit.
            Some(last) if n - last.0 < gap => {
                if strong > last.1 {
                    *last = (n, strong);
                }
            }
            _ => hits.push((n, strong)),
        }
    }
    hits
}

/// The frame at which the sound of a hit starts. A spectrum is made from some hops of sound,
/// so the hop at which a hit was seen says where the hit is to a few hops only. The hit
/// starts in the millisecond, of the sound of that spectrum, at which the level goes up the
/// most.
fn start_of_hit(sample: &Sample, at: usize, hop: f64) -> u32 {
    let frames = sample.frames();
    let channels = sample.channels.max(1) as usize;
    let step = ((sample.rate / 1000.0).round() as usize).max(1);
    let (from, to) = (((at as f64 - HALF) * hop).max(0.0) as usize, (((at as f64 + HALF) * hop) as usize).min(frames));
    let level = |frame: usize| (0..channels).map(|side| sample.data[side * frames + frame]).sum::<f32>().abs();
    // Nothing sounds before the start of the sample.
    let (mut before, mut best) = (if from == 0 { 0.0 } else { f32::MAX }, (0.0, from));
    for start in (from..to).step_by(step) {
        let now = (start..(start + step).min(to)).map(level).fold(0.0, f32::max);
        if now - before > best.0 {
            best = (now - before, start);
        }
        before = now;
    }
    best.1 as u32
}

/// Finds the hits, the tempo and the beats of a sound.
pub fn find(sample: &Sample) -> Found {
    let (changes, hop) = flux(sample);
    let hops_a_second = sample.rate / hop;
    let outline = outline(&changes, hops_a_second);
    let seen = hits_of(&outline, hops_a_second);
    let hits: Vec<(u32, f32)> = seen.iter().map(|(at, strength)| (start_of_hit(sample, *at, hop), *strength)).collect();
    let Some(length) = beat_length(&outline, hops_a_second) else {
        return Found { hits, ..Found::default() };
    };
    // A beat that is on a hit starts where the hit starts: the row of beats is from an
    // outline that is less sharp, so "on" is within a sixteenth of a beat. Each other beat is
    // as far from its hop as the hits are from theirs, in the mean.
    let late = |((at, _), (start, _)): (&(usize, f32), &(u32, f32))| *start as f64 - *at as f64 * hop;
    let mean_late = seen.iter().zip(&hits).map(late).sum::<f64>() / seen.len().max(1) as f64;
    let reach = (length / 16.0).max(HALF) as usize;
    let frame = |beat: usize| {
        let nearest = (0..seen.len()).min_by_key(|hit| seen[*hit].0.abs_diff(beat));
        let on_a_hit = nearest.filter(|hit| seen[*hit].0.abs_diff(beat) <= reach).map(|hit| hits[hit].0);
        (on_a_hit.unwrap_or((beat as f64 * hop + mean_late).max(0.0).round() as u32), on_a_hit.is_some())
    };
    let mut beats: Vec<(u32, bool)> = row_of_beats(&outline, length).into_iter().map(frame).collect();
    beats.dedup();
    Found { hits, tempo: Some(60.0 * hops_a_second / length), beats, hop }
}

fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

/// The steady row of beats that the beats that were found are in: the frame of its first
/// beat, and the frames from one beat to the next. None when fewer than 4 beats in 5 are
/// near their place in that row: the tempo of the sound moves.
pub fn steady(found: &Found, rate: f64) -> Option<(f64, f64)> {
    let beats = &found.beats;
    if beats.len() < 2 {
        return None;
    }
    let at = |n: usize| beats[n].0 as f64;
    let near = |(first, length): (f64, f64), n: usize| {
        let reach = STEADY * rate + if beats[n].1 { 0.0 } else { 3.0 * found.hop };
        (first + length * n as f64 - at(n)).abs() <= reach
    };
    // The length of a beat is the median of what it is from each beat to the beat half the
    // row further on. A beat in the wrong place moves a mean. It does not move this.
    let far = (beats.len() / 2).max(1);
    let length = median(&mut (0..beats.len() - far).map(|n| (at(n + far) - at(n)) / far as f64).collect::<Vec<_>>());
    let first_of = |length: f64| median(&mut (0..beats.len()).map(|n| at(n) - length * n as f64).collect::<Vec<_>>());
    let rough = (first_of(length), length);
    // Then the row that is nearest to the beats that are near that one. The beats on hits
    // say it best.
    let kept = |on_a_hit: bool| (0..beats.len()).filter(move |n| near(rough, *n) && (beats[*n].1 || !on_a_hit));
    let exact = line(kept(true).map(|n| (n as f64, at(n)))).or(line(kept(false).map(|n| (n as f64, at(n)))));
    let row = exact.unwrap_or(rough);
    // Most music that keeps its tempo has a whole number of beats a minute. If the beats are
    // in the row with the nearest whole tempo too, it is the row.
    let whole = 60.0 * rate / (60.0 * rate / row.1).round().max(1.0);
    let enough = |row: &(f64, f64)| 5 * (0..beats.len()).filter(|n| near(*row, *n)).count() >= 4 * beats.len();
    [(first_of(whole), whole), row].into_iter().find(enough)
}

/// The steady row that is nearest to these beats, by least squares. Each beat is its place
/// in the row and its frame. Returns the frame of the first beat of the row, and the frames
/// from one beat to the next. None for fewer than two beats.
pub fn line(beats: impl Iterator<Item = (f64, f64)> + Clone) -> Option<(f64, f64)> {
    let count = beats.clone().count() as f64;
    if count < 2.0 {
        return None;
    }
    let (mean_n, mean_at) =
        (beats.clone().map(|(n, _)| n).sum::<f64>() / count, beats.clone().map(|(_, at)| at).sum::<f64>() / count);
    let over: f64 = beats.clone().map(|(n, at)| (n - mean_n) * (at - mean_at)).sum();
    let under: f64 = beats.map(|(n, _)| (n - mean_n).powi(2)).sum();
    let length = over / under;
    Some((mean_at - length * mean_n, length))
}
