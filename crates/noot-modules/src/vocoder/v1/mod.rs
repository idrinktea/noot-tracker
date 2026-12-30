use noot_dsp::{Filter, HIGH as ABOVE, Osc, Wave, approach, db_to_gain};
use noot_module_api::*;
use std::f32::consts::{PI, SQRT_2};

/// The most bands there can be.
pub const MOST_BANDS: usize = 40;
/// A band does not follow the voice faster than this many turns of its own wave. Faster, it
/// would follow each turn of the wave, and that is heard as a rasp.
const TURNS: f32 = 2.0;
/// The hiss of "sibilance" goes into the bands above this.
const HISS_ABOVE_HZ: f32 = 3000.0;
/// "emphasis" lifts the voice above this.
const EMPHASIS_HZ: f32 = 2000.0;
/// What makes up for the bands: with more of them, each has less of the voice and of the carrier.
const GAIN: f32 = 3.0;
/// How loud the wave inside is.
const WAVE_LEVEL: f32 = 0.3;

pub const BANDS: usize = 0;
pub const LOW: usize = 1;
pub const HIGH: usize = 2;
pub const WIDTH: usize = 3;
pub const FORMANT: usize = 4;
pub const SPREAD: usize = 5;
pub const ATTACK: usize = 6;
pub const RELEASE: usize = 7;
pub const THRESHOLD: usize = 8;
pub const FREEZE: usize = 9;
pub const EMPHASIS: usize = 10;
pub const SIBILANCE: usize = 11;
pub const HIGHS: usize = 12;
pub const CARRIER_WAVE: usize = 13;
pub const CARRIER_NOTE: usize = 14;
pub const MIX: usize = 15;
pub const VOLUME: usize = 16;

/// The inputs: the sound that speaks, and the sound that is made to speak.
pub const VOICE: usize = 0;
pub const CARRIER: usize = 1;

pub const SAW: f32 = 0.0;
pub const SQUARE: f32 = 1.0;
pub const NOISE: f32 = 2.0;

const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];
const WAVES: [Str; 3] = [Str::new("saw"), Str::new("square"), Str::new("noise")];

/// Few bands that ring, and one note that does not move.
const ROBOT: [Set; 6] = [
    Set::new(BANDS, 8.0),
    Set::new(WIDTH, 0.5),
    Set::new(HIGH, 5000.0),
    Set::new(CARRIER_WAVE, SQUARE),
    Set::new(CARRIER_NOTE, 41.0),
    Set::new(VOLUME, 6.0),
];
/// Noise that speaks.
const WHISPER: [Set; 4] =
    [Set::new(BANDS, 24.0), Set::new(CARRIER_WAVE, NOISE), Set::new(HIGHS, 0.3), Set::new(VOLUME, 3.0)];
/// Many bands for clear words.
const SMOOTH: [Set; 4] =
    [Set::new(BANDS, 40.0), Set::new(HIGH, 12_000.0), Set::new(SIBILANCE, 0.5), Set::new(RELEASE, 50.0)];
/// The words run into each other, from side to side.
const PAD: [Set; 6] = [
    Set::new(BANDS, 24.0),
    Set::new(ATTACK, 40.0),
    Set::new(RELEASE, 800.0),
    Set::new(WIDTH, 1.5),
    Set::new(SPREAD, 0.7),
    Set::new(VOLUME, -3.0),
];

/// What a pass lets through: set once for all the passes of a band that are tuned the same.
#[derive(Clone, Copy, Default)]
struct Tuned {
    g: f32,
    k: f32,
    a1: f32,
    a2: f32,
}

impl Tuned {
    /// A pass around `hz` that is `k` times as wide as `hz` is high.
    fn new(hz: f32, k: f32, rate: f32) -> Self {
        let g = (PI * (hz / rate).clamp(0.0001, 0.49)).tan();
        let a1 = 1.0 / (1.0 + g * (g + k));
        Self { g, k, a1, a2: g * a1 }
    }
}

/// Lets through what is around one frequency (a state variable filter, as `noot_dsp::Filter`,
/// with what does not change from frame to frame worked out before).
#[derive(Clone, Copy, Default)]
struct Pass {
    a: f32,
    b: f32,
}

impl Pass {
    fn next(&mut self, tuned: &Tuned, x: f32) -> f32 {
        let v3 = x - self.b;
        let v1 = tuned.a1 * self.a + tuned.a2 * v3;
        let v2 = self.b + tuned.a2 * self.a + tuned.g * tuned.a2 * v3;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        tuned.k * v1
    }
}

#[derive(Clone, Copy, Default)]
struct Band {
    hz: f32,
    /// A band is two passes, one tuned a little under its middle and one a little over. The
    /// two together are flat over the band and steep at its edges (a Butterworth band pass).
    tuned: [Tuned; 2],
    /// What makes up for the two passes: each is quieter at the middle of the band than at its own.
    makeup: f32,
    /// The two passes of the voice, and those of each side of the carrier.
    voice: [Pass; 2],
    carrier: [[Pass; 2]; 2],
    /// How loud the voice is in this band.
    level: f32,
}

/// Makes one sound speak with the voice of another: the carrier is heard, band by band, as
/// loud as the voice is in that band.
pub struct Vocoder {
    rate: f32,
    bands: [Band; MOST_BANDS],
    /// What the bands were last tuned for: how many, from where to where, and how wide.
    tuned_for: [f32; 4],
    /// Lifts the highs of the voice that the bands listen to.
    emphasis: noot_dsp::Band,
    /// The voice above the highest band, left and right.
    highs: [Filter; 2],
    wave: Osc,
    seed: u32,
    /// The settings that glide: sibilance, highs, spread, mix and volume as a gain.
    now: [f32; 5],
    settled: bool,
}

impl Module for Vocoder {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.vocoder", "Vocoder")
        .inputs(&[Port::stereo("voice"), Port::stereo("carrier")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("bands", "", 4.0, MOST_BANDS as f32, 16.0),
            Param::new("bands low", "Hz", 40.0, 500.0, 80.0).exponential(),
            Param::new("bands high", "Hz", 2000.0, 16_000.0, 8000.0).exponential(),
            Param::new("bands width", "x", 0.25, 2.0, 1.0).exponential(),
            Param::new("formant", "semitones", -12.0, 12.0, 0.0),
            Param::new("spread", "", 0.0, 1.0, 0.0),
            Param::new("attack", "ms", 0.5, 200.0, 2.0).exponential(),
            Param::new("release", "ms", 5.0, 5000.0, 30.0).exponential(),
            Param::new("threshold", "dB", -80.0, -20.0, -80.0),
            Param::switch("freeze", &OFF_ON, 0),
            Param::new("emphasis", "dB", 0.0, 12.0, 6.0),
            Param::new("sibilance", "", 0.0, 1.0, 0.3),
            Param::new("highs", "", 0.0, 1.0, 0.0),
            Param::switch("carrier wave", &WAVES, 0),
            Param::new("carrier note", "note", 0.0, 127.0, 48.0),
            Param::new("mix", "", 0.0, 1.0, 1.0),
            Param::new("volume", "dB", -24.0, 24.0, 0.0),
        ]);
    const HELP: Help = Help::new(
        "Makes one sound speak with the voice of another. It has two inputs, and each has its name on the box. \
         Link the sound that speaks to the voice input: a voice, or a drum loop. Link the sound that is to speak \
         to the carrier input: a chord of a synth, a pad, a noise. The module cuts both into bands, from low to \
         high. Each band of the carrier is heard as loud as the voice is in that band, so the carrier gets the \
         vowels and the rhythm of the voice and keeps its own notes. A carrier with many overtones speaks most \
         clearly: a saw, not a sine. With nothing linked to the carrier input, a wave inside the module is the \
         carrier. Other vocoders call the voice the modulator.",
        &[
            Str::new(
                "How many bands the sound is cut into. With few the voice is coarse, as a robot of an old film. With many it is smooth, and the words are clearer. Sixteen is the sound of the classic machines.",
            ),
            Str::new("Where the lowest band starts. Raise it to keep the boom of a voice out."),
            Str::new("Where the highest band ends. Lower it for a darker and older sound."),
            Str::new(
                "How wide a band is, as so many times the room it has. Under 1 the bands are narrow: they ring and whistle. Over 1 they lie over each other and the sound is soft.",
            ),
            Str::new(
                "Moves the bands of the voice up or down against the bands of the carrier. Up, the voice is that of a smaller mouth. Down, of a larger one. The notes do not change.",
            ),
            Str::new(
                "Puts every second band more to the left, and the others more to the right. At 0 the bands are where the carrier is.",
            ),
            Str::new(
                "How fast a band opens when the voice gets louder in it. Short is clear. A low band is never faster than two turns of its own wave.",
            ),
            Str::new(
                "How fast a band closes when the voice gets quieter in it. Short is clear and can be rough. Long smears the words into each other, as a pad.",
            ),
            Str::new(
                "A band is closed while the voice is quieter than this in it. Raise it to keep breath and noise between the words from opening the bands.",
            ),
            Str::new(
                "On: every band stays as open as it is, whatever the voice does. The carrier holds the vowel of that moment.",
            ),
            Str::new(
                "Lifts the highs of the voice before the bands listen to it. A voice has far less in its highs than in its lows, so without this the high bands open only a little. More is brighter, and the words are clearer.",
            ),
            Str::new(
                "A hiss that is put into the high bands of the carrier, so that s, t and f of the voice are heard also with a carrier that has no highs.",
            ),
            Str::new("How much of the voice itself is heard above the highest band: its own s and t, as they are."),
            Str::new(
                "The wave inside, which is the carrier while nothing is linked to the carrier input: a saw, a square, or noise for a whisper.",
            ),
            Str::new("The note of the wave inside."),
            Str::new("The balance of the voice as it came in and the carrier that speaks: 1 is only the second."),
            Str::new("How loud the module is."),
        ],
    );

    const LISTING: Listing = Listing::new(group::MODULATION);

    const PARTS: &'static [Part] = &[
        Part::group("bands", &[BANDS as u32, LOW as u32, HIGH as u32, WIDTH as u32, FORMANT as u32, SPREAD as u32]),
        Part::group("follow", &[ATTACK as u32, RELEASE as u32, THRESHOLD as u32, FREEZE as u32]),
        Part::group("clear", &[EMPHASIS as u32, SIBILANCE as u32, HIGHS as u32]),
        Part::group("carrier", &[CARRIER_WAVE as u32, CARRIER_NOTE as u32]),
    ];

    const PRESETS: &'static [Preset] = &[
        // A new module is this one.
        Preset::new("Classic", &[]),
        Preset::new("Robot", &ROBOT),
        Preset::new("Whisper", &WHISPER),
        Preset::new("Smooth", &SMOOTH),
        Preset::new("Pad", &PAD),
    ];

    fn new() -> Self {
        Self {
            rate: 48_000.0,
            bands: [Band::default(); MOST_BANDS],
            tuned_for: [0.0; 4],
            emphasis: Default::default(),
            highs: [Filter::default(); 2],
            wave: Osc::default(),
            seed: 0x2545_f491,
            now: [0.0; 5],
            settled: false,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        self.tuned_for = [0.0; 4];
    }

    fn process(&mut self, p: &mut Process) {
        let (params, rate, frames) = (p.params, self.rate, p.frames);
        let count = (params[BANDS].round() as usize).clamp(4, MOST_BANDS);
        let low = params[LOW].max(10.0);
        let high = params[HIGH].clamp(2.0 * low, 0.45 * rate);
        let tune = [count as f32, low, high, params[WIDTH]];
        if tune != self.tuned_for {
            self.tune(count, low, high, params[WIDTH]);
            self.tuned_for = tune;
        }
        self.emphasis.high_shelf(EMPHASIS_HZ, params[EMPHASIS], rate);
        // The voice above the highest band, with no ring at the edge.
        self.highs.iter_mut().for_each(|filter| filter.set(high, 0.31, rate));

        // How fast each band opens and closes.
        let frozen = params[FREEZE] > 0.5;
        let mut speeds = [[0.0; 2]; MOST_BANDS];
        for (speed, band) in speeds.iter_mut().zip(&self.bands[..count]) {
            let least = TURNS * 1000.0 / band.hz;
            *speed = [approach(params[ATTACK].max(least), rate), approach(params[RELEASE].max(least), rate)];
        }
        // The band of the voice that opens each band of the carrier: the one so many bands
        // under it, and how much of the one after that.
        let shift = params[FORMANT] / 12.0 * count as f32 / (high / low).log2();
        let mut from = [(0isize, 0.0f32); MOST_BANDS];
        for (band, from) in from[..count].iter_mut().enumerate() {
            let at = band as f32 - shift;
            *from = (at.floor() as isize, at - at.floor());
        }
        let floor = db_to_gain(params[THRESHOLD].max(-79.9));
        let gated = params[THRESHOLD] > -79.5;

        let glide = approach(20.0, rate);
        let goals = [params[SIBILANCE], params[HIGHS], params[SPREAD], params[MIX], db_to_gain(params[VOLUME])];
        if !self.settled {
            (self.now, self.settled) = (goals, true);
        }
        let inside = p.linked >> CARRIER & 1 == 0;
        let wave = params[CARRIER_WAVE].round();
        let step = 440.0 * noot_dsp::semitones(params[CARRIER_NOTE].round() - 69.0) / rate;
        let gain = GAIN * (count as f32).sqrt();

        let (voice, carrier, output) = (p.inputs.port(VOICE), p.inputs.port(CARRIER), p.outputs.port(0));
        for i in 0..frames {
            for (now, goal) in self.now.iter_mut().zip(goals) {
                *now += (goal - *now) * glide;
            }
            let [sibilance, highs, spread, mix, volume] = self.now;
            let said = [voice[i], voice[frames + i]];
            let mono = self.emphasis.next(0.5 * (said[0] + said[1]));
            let carried = match (inside, wave) {
                (false, _) => [carrier[i], carrier[frames + i]],
                (true, NOISE) => [WAVE_LEVEL * self.chance(); 2],
                (true, SQUARE) => [WAVE_LEVEL * self.wave.next(Wave::Square, step); 2],
                (true, _) => [WAVE_LEVEL * self.wave.next(Wave::Saw, step); 2],
            };
            let hiss = sibilance * WAVE_LEVEL * self.chance();

            for (band, speed) in self.bands[..count].iter_mut().zip(&speeds) {
                let once = band.voice[0].next(&band.tuned[0], mono);
                let heard = band.voice[1].next(&band.tuned[1], once).abs() * band.makeup;
                if !frozen {
                    band.level += (heard - band.level) * speed[(heard < band.level) as usize];
                }
            }
            let mut speaks = [0.0f32; 2];
            for n in 0..count {
                // Under the lowest band and over the highest there is no voice.
                let of = |band: isize| usize::try_from(band).ok().filter(|band| *band < count);
                let voice = |band: isize| of(band).map_or(0.0, |band| self.bands[band].level);
                let (under, part) = from[n];
                let mut level = voice(under) * (1.0 - part) + voice(under + 1) * part;
                if gated {
                    level *= ((level - floor) / floor).clamp(0.0, 1.0);
                }
                let band = &mut self.bands[n];
                let (tuned, hiss) = (band.tuned, if band.hz > HISS_ABOVE_HZ { hiss } else { 0.0 });
                // Where two bands meet, the one is a half turn of the wave behind the other.
                // Every second band is turned over, so that the two add up there.
                level *= if n % 2 == 0 { band.makeup } else { -band.makeup };
                // Every second band is more to the left, and the others more to the right.
                let sides = if n % 2 == 0 { [1.0, 1.0 - spread] } else { [1.0 - spread, 1.0] };
                for side in 0..2 {
                    let [first, second] = &mut band.carrier[side];
                    let once = first.next(&tuned[0], carried[side] + hiss);
                    speaks[side] += second.next(&tuned[1], once) * level * sides[side];
                }
            }
            for side in 0..2 {
                let above = self.highs[side].next(said[side])[ABOVE];
                let wet = gain * speaks[side] + highs * above;
                output[side * frames + i] = (said[side] + (wet - said[side]) * mix) * volume;
            }
        }
    }
}

impl Vocoder {
    /// Tunes the bands: each is as wide in octaves as the next, from `low` to `high`.
    fn tune(&mut self, count: usize, low: f32, high: f32, width: f32) {
        // With another number of bands every band is somewhere else: they all start again.
        if count as f32 != self.tuned_for[0] {
            self.bands = [Band::default(); MOST_BANDS];
        }
        let ratio = (high / low).powf(1.0 / count as f32);
        // How wide a band is, as a part of its middle.
        let wide = (ratio.sqrt() - 1.0 / ratio.sqrt()) * width;
        // The two passes of a band are tuned `apart` times under and over its middle, and
        // each is `k` times as wide as it is high.
        let c = wide / (2.0 * SQRT_2);
        let m = (1.0 + 4.0 * c.powi(4)).sqrt();
        let (u, v) = (((m - 1.0) / 2.0).sqrt(), ((m + 1.0) / 2.0).sqrt());
        let apart = ((c + u).powi(2) + (c + v).powi(2)).sqrt();
        let k = 2.0 * (c + u) / apart;
        let makeup = 1.0 + ((apart - 1.0 / apart) / k).powi(2);
        for (n, band) in self.bands[..count].iter_mut().enumerate() {
            band.hz = low * ratio.powf(n as f32 + 0.5);
            band.tuned = [Tuned::new(band.hz / apart, k, self.rate), Tuned::new(band.hz * apart, k, self.rate)];
            band.makeup = makeup;
        }
    }

    /// A number from -1 to 1 that nothing can tell from chance.
    fn chance(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 17;
        self.seed ^= self.seed << 5;
        (self.seed >> 8) as f32 / (1 << 23) as f32 - 1.0
    }
}
