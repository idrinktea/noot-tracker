//! "Hits and tones": a sound as two sounds, the part that starts suddenly and the part
//! that sounds on.
//!
//! In a picture of a sound over time and pitch, a hit is a line up and down: short in time,
//! and in many pitches at once. A tone is a line from left to right: long in time, and in
//! one pitch. The middle value of what is around a point along time keeps the tones and
//! loses the hits. The middle value along pitch keeps the hits and loses the tones. How
//! much the one is of both is the share of each point that goes to the tones. (This is the
//! median filter method of D. Fitzgerald, 2010.)

use crate::analysis::fft;
use noot_core::Sample;
use std::f32::consts::TAU;
use std::ops::Range;

/// How long a look at the sound is, in seconds. The number of frames of a look is the power
/// of two that is nearest.
const LOOK: f64 = 0.046;
/// A look starts every fourth of its length.
const OVERLAP: usize = 4;
/// How many looks, and how many pitches, a middle value is taken over.
const AROUND: usize = 31;

/// One look at the sound: the spectrum of each channel, and how strong each pitch is in all
/// channels together.
struct Look {
    spectra: Vec<(Vec<f32>, Vec<f32>)>,
    strength: Vec<f32>,
}

fn middle(values: &mut [f32]) -> f32 {
    let half = values.len() / 2;
    *values.select_nth_unstable_by(half, f32::total_cmp).1
}

/// The hits and the tones of a part of a sound, each as long as the sound and silent outside
/// the part. The two add up to the sound. `progress` hears how far the work is, from 0 to 1.
/// When it answers false the work stops, and nothing is returned.
pub(crate) fn hits_and_tones(
    sound: &Sample,
    part: Range<usize>,
    progress: &mut dyn FnMut(f32) -> bool,
) -> Option<[Sample; 2]> {
    let (frames, channels) = (sound.frames(), sound.channels as usize);
    let size = 1usize << (sound.rate * LOOK).log2().round().clamp(6.0, 14.0) as u32;
    let (hop, pitches, half) = (size / OVERLAP, size / 2 + 1, AROUND / 2);
    // With this window on the way in and on the way out, the looks that cover a frame add
    // up to 1.5 times the frame.
    let window: Vec<f32> = (0..size).map(|i| 0.5 - 0.5 * (TAU * i as f32 / size as f32).cos()).collect();
    let length = part.len();
    // The first look ends one step into the part, and the last one starts before its end:
    // so each frame of the part is in four looks.
    let looks = (length + size).div_ceil(hop) - 1;
    let start_of = |look: usize| ((look + 1) * hop) as isize - size as isize;

    let mut made = [vec![0.0f32; channels * frames], vec![0.0f32; channels * frames]];
    let mut recent: std::collections::VecDeque<Look> = std::collections::VecDeque::new();
    let (mut along, mut across) = (vec![0.0f32; pitches], vec![0.0f32; pitches]);
    let (mut re, mut im) = (vec![0.0f32; size], vec![0.0f32; size]);
    // Looks come in at the end of `recent`. The look whose shares are worked out is `half`
    // looks behind the newest, so that it has as many after it as before it.
    for coming in 0..looks + half {
        if coming < looks {
            let start = start_of(coming);
            let mut look = Look { spectra: Vec::new(), strength: vec![0.0; pitches] };
            for channel in 0..channels {
                let wave = &sound.data[channel * frames + part.start..][..length];
                for i in 0..size {
                    let at = start + i as isize;
                    re[i] = if (0..length as isize).contains(&at) { wave[at as usize] * window[i] } else { 0.0 };
                }
                im.fill(0.0);
                fft(&mut re, &mut im);
                (0..pitches).for_each(|pitch| look.strength[pitch] += re[pitch].hypot(im[pitch]));
                look.spectra.push((re.clone(), im.clone()));
            }
            recent.push_back(look);
        }
        let Some(now) = coming.checked_sub(half) else { continue };
        // `recent` starts with the look that is `half` before this one, or with the first look.
        let first = now.saturating_sub(half);
        while recent.len() > coming.min(looks - 1) + 1 - first {
            recent.pop_front();
        }
        let look = &recent[now - first];
        let mut values = [0.0f32; AROUND];
        for pitch in 0..pitches {
            let count = recent.len();
            (0..count).for_each(|other| values[other] = recent[other].strength[pitch]);
            along[pitch] = middle(&mut values[..count]);
            let (low, high) = (pitch.saturating_sub(half), (pitch + half).min(pitches - 1));
            let count = high - low + 1;
            values[..count].copy_from_slice(&look.strength[low..=high]);
            across[pitch] = middle(&mut values[..count]);
        }
        let start = start_of(now);
        for channel in 0..channels {
            let (real, imaginary) = &look.spectra[channel];
            for (hits, out) in made.iter_mut().enumerate() {
                for i in 0..size {
                    let pitch = i.min(size - i);
                    let (tone, hit) = (along[pitch] * along[pitch], across[pitch] * across[pitch]);
                    let of_tones = if tone + hit > 0.0 { tone / (tone + hit) } else { 0.5 };
                    let share = if hits == 0 { 1.0 - of_tones } else { of_tones };
                    // Turned round, so that the same sum takes the spectrum back to a wave.
                    (re[i], im[i]) = (real[i] * share, -imaginary[i] * share);
                }
                fft(&mut re, &mut im);
                let wave = &mut out[channel * frames + part.start..][..length];
                for i in 0..size {
                    let at = start + i as isize;
                    if (0..length as isize).contains(&at) {
                        wave[at as usize] += re[i] * window[i] / (size as f32 * 1.5);
                    }
                }
            }
        }
        if !progress((now + 1) as f32 / looks as f32) {
            return None;
        }
    }
    let [hits, tones] = made;
    let like = |data: Vec<f32>| Sample {
        channels: sound.channels,
        rate: sound.rate,
        bits: sound.bits,
        data,
        state: Default::default(),
    };
    Some([like(hits), like(tones)])
}
