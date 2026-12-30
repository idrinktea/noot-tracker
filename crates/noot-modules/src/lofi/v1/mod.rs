use noot_dsp::{BAND, Band, DelayLine, Filter, HIGH, LOW, SoftClip, approach, between, db_to_gain};
use noot_module_api::*;
use std::f32::consts::{PI, TAU};

pub const WOW: usize = 0;
pub const WOW_RATE: usize = 1;
pub const FLUTTER: usize = 2;
pub const FLUTTER_RATE: usize = 3;
pub const RANDOM: usize = 4;
pub const DRIVE: usize = 5;
pub const HEAD_BUMP: usize = 6;
pub const LOW_CUT: usize = 7;
pub const HIGH_CUT: usize = 8;
pub const DROPOUTS: usize = 9;
pub const HISS: usize = 10;
pub const CRACKLE: usize = 11;
pub const HUM: usize = 12;
pub const MAINS: usize = 13;
pub const BITS: usize = 14;
pub const SAMPLE_RATE: usize = 15;
pub const STEREO: usize = 16;
pub const MIX: usize = 17;

const MAINS_HZ: [Str; 2] = [Str::new("50 Hz"), Str::new("60 Hz")];

/// The filters are set again, and the dropouts are thrown, once in this many frames.
const STEP: usize = 16;
/// The longest that the wow and the flutter hold the sound back, in seconds. A wow of 50
/// cents at 0.1 Hz needs 0.093.
const LONGEST: f32 = 0.1;
/// The resonance at which a filter has no bump at its cutoff.
const FLAT: f32 = 0.308;
/// The noises stop this long after the sound that comes in, in seconds.
const STAYS_AWAKE: f32 = 0.5;
/// The highs are lifted before the tape is driven, and put back after, so that they bend
/// first: from this frequency up, by this many dB.
const EMPHASIS: (f32, f32) = (4000.0, 6.0);
/// A sound at this level comes out of the drive as loud at its peaks as it went in.
const USUAL_LEVEL: f32 = 0.5;
/// Where the head bump is, and how wide in octaves.
const BUMP: (f32, f32) = (80.0, 1.0);
/// The most dropouts in a second, how many dB the deepest takes off, the share of the high
/// cut that it leaves, and the shortest and the longest in seconds.
const MOST_DROPOUTS: f32 = 2.0;
const DEEPEST_DB: f32 = 20.0;
const DULLEST: f32 = 0.1;
const DROPOUT_SECONDS: (f32, f32) = (0.02, 0.2);
/// The most crackles and the most pops in a second, and where each sounds.
const MOST_CRACKLES: f32 = 40.0;
const MOST_POPS: f32 = 3.0;
const CRACKLE_HZ: f32 = 3000.0;
const POP_HZ: f32 = 250.0;
/// The hiss has little below this frequency.
const HISS_ABOVE_HZ: f32 = 800.0;
/// How loud the hum is on average, for a hum of full size: a tone and its first two
/// overtones, at a half and a quarter.
const HUM_SIZE: f32 = 0.81;

/// The next random number, from -1 to 1.
fn random(luck: &mut u32) -> f32 {
    *luck ^= *luck << 13;
    *luck ^= *luck >> 17;
    *luck ^= *luck << 5;
    (*luck >> 8) as f32 / (1 << 23) as f32 - 1.0
}

/// One of the two ways that the speed of a tape changes: the wow or the flutter. The sound
/// is held back by a time that goes up and down, which moves its pitch. The time never
/// goes below nothing, so all of the swing is to one side.
#[derive(Default)]
struct Wobble {
    /// How far through this half turn it is, from 0 to 1, and whether it is the second half.
    at: f32,
    second: bool,
    /// The random path of each side in this half turn: where it starts and where it ends.
    paths: [[f32; 2]; 2],
    /// Half of the longest time that it holds the sound back, in frames, as it is now.
    swing: f32,
}

impl Wobble {
    /// The swing that moves the pitch by `cents` at most, in frames.
    fn swing_for(cents: f32, hz: f32, rate: f32) -> f32 {
        (2f32.powf(cents / 1200.0) - 1.0) / (TAU * hz) * rate
    }

    fn step(&mut self, hz: f32, rate: f32, luck: &mut u32) {
        self.at += 2.0 * hz / rate;
        if self.at >= 1.0 {
            self.at -= 1.0;
            self.second = !self.second;
            for path in &mut self.paths {
                *path = [path[1], random(luck)];
            }
        }
    }

    /// How many frames it holds each side back now. `random` is the share of the random
    /// path in place of the even swing. `stereo` is how far apart the two sides are.
    fn holds_back(&self, random: f32, stereo: f32) -> [f32; 2] {
        let turn = (self.at + self.second as u8 as f32) / 2.0;
        // A random path is as steep at its steepest as the even swing is.
        let ease = 0.5 - 0.5 * (PI * self.at).cos();
        let paths = self.paths.map(|[from, to]| from + (to - from) * ease);
        [0, 1].map(|side| {
            let even = (TAU * (turn + 0.5 * stereo * side as f32)).sin();
            let path = paths[0] + (paths[side] - paths[0]) * stereo;
            self.swing * (1.0 + even + (path - even) * random)
        })
    }
}

/// A crackle or a pop: a short push into a filter that rings at its pitch.
#[derive(Default)]
struct Click {
    filter: Filter,
    /// How many frames of the push are left, and how hard it is.
    left: usize,
    push: f32,
}

impl Click {
    fn next(&mut self) -> f32 {
        let push = if self.left > 0 { self.push } else { 0.0 };
        self.left = self.left.saturating_sub(1);
        self.filter.next(push)[BAND]
    }
}

#[derive(Default)]
struct Side {
    /// The last stretch of the sound, which the wow and the flutter read at a place that moves.
    line: DelayLine,
    lift: Band,
    drop: Band,
    clip: SoftClip,
    bump: Band,
    low_cut: Filter,
    high_cut: Filter,
    /// The low end of the hiss, to be taken off it.
    hiss: f32,
    crackle: Click,
    pop: Click,
    /// What the digital part holds until it takes the next frame.
    held: f32,
}

/// Makes a sound worse in the ways that old machines do: a tape whose speed is not steady
/// and that is driven, dull, worn and noisy, the crackle of a record, the hum of the
/// mains, and the few bits and the low sample rate of an old sampler.
pub struct Lofi {
    rate: f32,
    sides: [Side; 2],
    wow: Wobble,
    flutter: Wobble,
    luck: u32,
    /// False until the first sound: there is nothing to glide from.
    started: bool,
    /// How many frames are left until the filters are set again.
    left: usize,
    random: f32,
    stereo: f32,
    /// How hard the sound is pushed into the curve of the tape.
    push: f32,
    mix: f32,
    /// A dropout: how many steps of it are left, how deep it is from 0 to 1, how deep the
    /// sound is in it now, and how loud that leaves the sound.
    drop_for: usize,
    deep: f32,
    dip: f32,
    fade: f32,
    /// How many frames ago a sound last came in, and how loud the noises are for that.
    quiet: usize,
    awake: f32,
    hum_at: f32,
    /// How near the digital part is to its next frame: at 1 it takes one.
    due: f32,
    glide: f32,
    slow: f32,
}

impl Lofi {
    /// Throws the dropouts and sets the filters. Called once in `STEP` frames.
    fn tune(&mut self, set: &[f32]) {
        let over = |seconds: f32| approach(seconds * 1000.0 / STEP as f32, self.rate);
        if self.drop_for > 0 {
            self.drop_for -= 1;
        } else {
            self.deep = 0.0;
            let chance = MOST_DROPOUTS * set[DROPOUTS] * STEP as f32 / self.rate;
            if (random(&mut self.luck) + 1.0) / 2.0 < chance {
                let (shortest, longest) = DROPOUT_SECONDS;
                let seconds = shortest + (longest - shortest) * (random(&mut self.luck) + 1.0) / 2.0;
                self.drop_for = (seconds * self.rate) as usize / STEP;
                self.deep = set[DROPOUTS] * (0.75 + 0.25 * random(&mut self.luck));
            }
        }
        self.dip += (self.deep - self.dip) * over(0.01);
        let awake = if (self.quiet as f32) < STAYS_AWAKE * self.rate { 1.0 } else { 0.0 };
        self.awake += (awake - self.awake) * over(0.1);
        for side in &mut self.sides {
            side.bump.bell(BUMP.0, set[HEAD_BUMP], BUMP.1, self.rate);
            side.low_cut.set(set[LOW_CUT], FLAT, self.rate);
            side.high_cut.set(set[HIGH_CUT] * DULLEST.powf(self.dip), FLAT, self.rate);
        }
    }
}

impl Module for Lofi {
    const DESCRIPTOR: Descriptor =
        Descriptor::new("noot.lofi", "Lo-fi").inputs(&[Port::stereo("in")]).outputs(&[Port::stereo("out")]).params(&[
            Param::new("wow", "cents", 0.0, 50.0, 6.0),
            Param::new("wow rate", "Hz", 0.1, 5.0, 0.55).exponential(),
            Param::new("flutter", "cents", 0.0, 20.0, 2.0),
            Param::new("flutter rate", "Hz", 4.0, 30.0, 9.0).exponential(),
            Param::new("random", "", 0.0, 1.0, 0.4),
            Param::new("drive", "", 0.0, 1.0, 0.3),
            Param::new("head bump", "dB", 0.0, 6.0, 2.0),
            Param::new("low cut", "Hz", 20.0, 500.0, 30.0).exponential(),
            Param::new("high cut", "Hz", 1000.0, 20_000.0, 10_000.0).exponential(),
            Param::new("dropouts", "", 0.0, 1.0, 0.1),
            Param::new("hiss", "dB", -60.0, -20.0, -56.0),
            Param::new("crackle", "", 0.0, 1.0, 0.0),
            Param::new("hum", "dB", -60.0, -20.0, -60.0),
            Param::switch("mains", &MAINS_HZ, 0),
            Param::new("bits", "", 4.0, 16.0, 16.0),
            Param::new("sample rate", "Hz", 1000.0, 48_000.0, 48_000.0).exponential(),
            Param::new("stereo", "", 0.0, 1.0, 0.1),
            Param::new("mix", "", 0.0, 1.0, 1.0),
        ]);
    const HELP: Help = Help::new(
        "Makes a sound worse in the ways that old machines do. A new one is a cassette in fair condition. The \
         settings are in four groups, and each group can be turned right off: the speed of the tape, the tape \
         itself, the noises, and the digital part of an old sampler. The noises are heard only while a sound comes \
         in, and for half a second after it.",
        &[
            Str::new("How far the slow change of the tape speed moves the pitch up and down. At 0 there is none."),
            Str::new("How fast the wow goes round. A record that is not flat gives 0.55 Hz."),
            Str::new("How far the fast change of the tape speed moves the pitch. It makes a sound rough and unsure."),
            Str::new("How fast the flutter goes round."),
            Str::new(
                "How uneven the wow and the flutter are. At 0 they go round evenly, as a machine does that is bent. \
                 Right up they wander, as a worn machine does.",
            ),
            Str::new(
                "How hard the sound is pushed onto the tape. The tape rounds the peaks off, the high end first. At \
                 0 it changes nothing. A sound at half level stays as loud as it was.",
            ),
            Str::new("The lift in the low end that the head of a tape machine gives, around 80 Hz."),
            Str::new("Takes the low end off, below this frequency. A telephone has 300 Hz."),
            Str::new("Takes the high end off, above this frequency. A cassette has 10 kHz, a telephone 3.4 kHz."),
            Str::new(
                "How often the tape loses the sound for a moment, and how much of it: the sound dips and goes \
                 dull. Right up there are two in a second, of up to 20 dB.",
            ),
            Str::new("How loud the hiss of the tape is. Right down there is none."),
            Str::new("How many crackles and pops of a record there are, and how loud they are."),
            Str::new("How loud the hum of the mains is. Right down there is none."),
            Str::new("The pitch of the hum: 50 Hz in Europe and most of the world, 60 Hz in the Americas."),
            Str::new("How many bits the digital part keeps. An old sampler has 12. At 16 nothing is heard of it."),
            Str::new(
                "How many times in a second the digital part takes the sound. An old sampler has about 26 kHz. \
                 Nothing smooths the steps, so they ring high above the sound.",
            ),
            Str::new(
                "How different the two sides are: the wow and the flutter of the right side run behind those of \
                 the left, and each side has more of its own noise. At 0 a sound with both sides the same stays so.",
            ),
            Str::new(
                "The balance of the sound as it came in and the worse one: 1 is only the worse one. Between the \
                 two, the wow sweeps against the clean sound, as a flanger does.",
            ),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::DRIVE);

    const PARTS: &'static [Part] = &[
        Part::group("tape speed", &[WOW as u32, WOW_RATE as u32, FLUTTER as u32, FLUTTER_RATE as u32, RANDOM as u32]),
        Part::group("tape", &[DRIVE as u32, HEAD_BUMP as u32, LOW_CUT as u32, HIGH_CUT as u32, DROPOUTS as u32]),
        Part::group("noise", &[MAINS as u32, HISS as u32, CRACKLE as u32, HUM as u32]),
        Part::group("digital", &[BITS as u32, SAMPLE_RATE as u32]),
    ];

    const PRESETS: &'static [Preset] = &[
        // A new module is this one.
        Preset::new("Cassette", &[]),
        Preset::new(
            "Studio tape",
            &[
                Set::new(WOW, 2.0),
                Set::new(FLUTTER, 0.5),
                Set::new(DRIVE, 0.4),
                Set::new(HEAD_BUMP, 3.0),
                Set::new(HIGH_CUT, 16_000.0),
                Set::new(DROPOUTS, 0.0),
                Set::new(HISS, -60.0),
            ],
        ),
        Preset::new(
            "Worn cassette",
            &[
                Set::new(WOW, 14.0),
                Set::new(FLUTTER, 6.0),
                Set::new(RANDOM, 0.7),
                Set::new(DRIVE, 0.45),
                Set::new(HIGH_CUT, 6000.0),
                Set::new(DROPOUTS, 0.4),
                Set::new(HISS, -46.0),
                Set::new(STEREO, 0.2),
            ],
        ),
        Preset::new(
            "Broken deck",
            &[
                Set::new(WOW, 40.0),
                Set::new(WOW_RATE, 0.3),
                Set::new(FLUTTER, 15.0),
                Set::new(FLUTTER_RATE, 12.0),
                Set::new(RANDOM, 1.0),
                Set::new(DRIVE, 0.7),
                Set::new(HIGH_CUT, 3500.0),
                Set::new(DROPOUTS, 0.9),
                Set::new(HISS, -38.0),
                Set::new(STEREO, 0.6),
            ],
        ),
        Preset::new(
            "Old record",
            &[
                Set::new(WOW, 8.0),
                Set::new(FLUTTER, 0.0),
                Set::new(RANDOM, 0.2),
                Set::new(DRIVE, 0.2),
                Set::new(HEAD_BUMP, 0.0),
                Set::new(LOW_CUT, 60.0),
                Set::new(HIGH_CUT, 8000.0),
                Set::new(DROPOUTS, 0.0),
                Set::new(HISS, -58.0),
                Set::new(CRACKLE, 0.5),
                Set::new(HUM, -54.0),
            ],
        ),
        Preset::new(
            "Old sampler",
            &[
                Set::new(WOW, 0.0),
                Set::new(FLUTTER, 0.0),
                Set::new(DRIVE, 0.15),
                Set::new(HEAD_BUMP, 0.0),
                Set::new(LOW_CUT, 20.0),
                Set::new(HIGH_CUT, 20_000.0),
                Set::new(DROPOUTS, 0.0),
                Set::new(HISS, -60.0),
                Set::new(BITS, 12.0),
                Set::new(SAMPLE_RATE, 26_040.0),
                Set::new(STEREO, 0.0),
            ],
        ),
        Preset::new(
            "Telephone",
            &[
                Set::new(WOW, 0.0),
                Set::new(FLUTTER, 0.0),
                Set::new(DRIVE, 0.5),
                Set::new(HEAD_BUMP, 0.0),
                Set::new(LOW_CUT, 300.0),
                Set::new(HIGH_CUT, 3400.0),
                Set::new(DROPOUTS, 0.0),
                Set::new(HISS, -50.0),
                Set::new(BITS, 8.0),
                Set::new(SAMPLE_RATE, 8000.0),
                Set::new(STEREO, 0.0),
            ],
        ),
        Preset::new(
            "Radio",
            &[
                Set::new(WOW, 0.0),
                Set::new(FLUTTER, 0.0),
                Set::new(DRIVE, 0.35),
                Set::new(HEAD_BUMP, 0.0),
                Set::new(LOW_CUT, 120.0),
                Set::new(HIGH_CUT, 4500.0),
                Set::new(DROPOUTS, 0.0),
                Set::new(HISS, -44.0),
                Set::new(HUM, -52.0),
                Set::new(STEREO, 0.0),
            ],
        ),
    ];

    fn new() -> Self {
        Self {
            rate: 0.0,
            sides: Default::default(),
            wow: Wobble::default(),
            flutter: Wobble::default(),
            luck: 0x2545_F491,
            started: false,
            left: 0,
            random: 0.0,
            stereo: 0.0,
            push: 0.0,
            mix: 0.0,
            drop_for: 0,
            deep: 0.0,
            dip: 0.0,
            fade: 1.0,
            quiet: usize::MAX,
            awake: 0.0,
            hum_at: 0.0,
            due: 1.0,
            glide: 0.0,
            slow: 0.0,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        for side in &mut self.sides {
            side.line = DelayLine::new((LONGEST * self.rate) as usize + 8);
            side.lift.high_shelf(EMPHASIS.0, EMPHASIS.1, self.rate);
            side.drop.high_shelf(EMPHASIS.0, -EMPHASIS.1, self.rate);
            side.crackle.filter.set(CRACKLE_HZ, 0.0, self.rate);
            side.pop.filter.set(POP_HZ, 0.3, self.rate);
        }
        self.glide = approach(20.0, self.rate);
        self.slow = approach(500.0, self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        let (set, rate) = (p.params, self.rate);
        let swings = [
            Wobble::swing_for(set[WOW], set[WOW_RATE], rate),
            Wobble::swing_for(set[FLUTTER], set[FLUTTER_RATE], rate),
        ];
        let push = 16f32.powf(set[DRIVE]) - 1.0;
        if !self.started {
            self.started = true;
            (self.wow.swing, self.flutter.swing) = (swings[0], swings[1]);
            (self.random, self.stereo, self.push, self.mix) = (set[RANDOM], set[STEREO], push, set[MIX]);
        }
        // White noise from -1 to 1 is on average as loud as a steady 0.577.
        let (hiss, hum) = (db_to_gain(set[HISS]) / 0.577, db_to_gain(set[HUM]) / HUM_SIZE);
        let hiss_keep = 1.0 - (-TAU * HISS_ABOVE_HZ / rate).exp();
        let crackle = set[CRACKLE];
        let chances = [MOST_CRACKLES, MOST_POPS].map(|most| most * crackle * crackle / rate);
        let mains = if set[MAINS] < 0.5 { 50.0 } else { 60.0 };
        // The steps of loudness on each side of silence, and how much of a frame the
        // digital part moves on in one frame of the sound.
        let steps = 2f32.powf(set[BITS] - 1.0);
        let every = (set[SAMPLE_RATE] / rate).min(1.0);
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            if self.left == 0 {
                self.left = STEP;
                self.tune(set);
            }
            self.left -= 1;
            self.wow.swing += (swings[0] - self.wow.swing) * self.slow;
            self.flutter.swing += (swings[1] - self.flutter.swing) * self.slow;
            self.random += (set[RANDOM] - self.random) * self.slow;
            self.stereo += (set[STEREO] - self.stereo) * self.slow;
            self.push += (push - self.push) * self.glide;
            self.mix += (set[MIX] - self.mix) * self.glide;
            self.fade += (db_to_gain(-DEEPEST_DB * self.dip) - self.fade) * self.glide;
            self.wow.step(set[WOW_RATE], rate, &mut self.luck);
            self.flutter.step(set[FLUTTER_RATE], rate, &mut self.luck);
            let (wow, flutter) =
                (self.wow.holds_back(self.random, self.stereo), self.flutter.holds_back(self.random, self.stereo));

            let dry = [input[i], input[p.frames + i]];
            self.quiet = if dry[0].abs().max(dry[1].abs()) > 1e-4 { 0 } else { self.quiet.saturating_add(1) };
            let mut noises = [0.0; 2];
            for (side, noise) in self.sides.iter_mut().zip(&mut noises) {
                let white = random(&mut self.luck);
                side.hiss += (white - side.hiss) * hiss_keep;
                let dice = (random(&mut self.luck) + 1.0) / 2.0;
                if dice < chances[0] + chances[1] {
                    // Half a turn of the pitch that it rings at.
                    let (click, hz) =
                        if dice < chances[0] { (&mut side.crackle, CRACKLE_HZ) } else { (&mut side.pop, POP_HZ) };
                    click.left = (rate / (2.0 * hz)) as usize;
                    click.push = random(&mut self.luck) * (0.2 + 0.5 * crackle);
                }
                *noise = (white - side.hiss) * hiss + side.crackle.next() + side.pop.next();
            }
            // The right side has its own noise for as much as the sides are apart, and is
            // as loud as the left however far that is.
            let apart = self.stereo;
            noises[1] = (noises[0] + (noises[1] - noises[0]) * apart) / ((1.0 - apart).powi(2) + apart * apart).sqrt();
            self.hum_at = (self.hum_at + mains / rate).fract();
            let turn = TAU * self.hum_at;
            let hum = (turn.sin() + 0.5 * (2.0 * turn).sin() + 0.25 * (3.0 * turn).sin()) * hum;

            self.due += every;
            let takes = self.due >= 1.0;
            if takes {
                self.due -= 1.0;
            }
            let back = USUAL_LEVEL / (USUAL_LEVEL * self.push).tanh();
            for (s, side) in self.sides.iter_mut().enumerate() {
                side.line.write(dry[s]);
                let ago = wow[s] + flutter[s];
                let whole = ago as usize;
                let line = &side.line;
                let around = [line.tap(whole + 3), line.tap(whole + 2), line.tap(whole + 1), line.tap(whole)];
                let mut sound = between(around, 1.0 - (ago - whole as f32));
                if self.push > 0.001 {
                    sound = side.drop.next(side.clip.next(side.lift.next(sound) * self.push, 0.0) * back);
                }
                sound = side.high_cut.next(side.low_cut.next(side.bump.next(sound))[HIGH])[LOW] * self.fade;
                sound += (noises[s] + hum) * self.awake;
                if takes {
                    side.held = (sound * steps).round() / steps;
                }
                let at = s * p.frames + i;
                // Written so that all of one is exactly that one.
                output[at] = dry[s] * (1.0 - self.mix) + side.held * self.mix;
            }
        }
    }
}
