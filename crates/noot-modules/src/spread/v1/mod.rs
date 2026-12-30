use noot_dsp::{Band, DelayLine, Filter, HIGH, Shifter, approach, semitones};
use noot_module_api::*;

pub const SPREAD: usize = 0;
pub const WIDTH: usize = 1;
pub const KIND: usize = 2;
pub const DELAY: usize = 3;
pub const DETUNE: usize = 4;
pub const MONO_BELOW: usize = 5;
pub const SIDE_HIGH_GAIN: usize = 6;

/// The positions of "type".
pub const DIFFUSE: f32 = 0.0;
pub const DELAYED: f32 = 1.0;
pub const DETUNED: f32 = 2.0;
pub const HAAS: f32 = 3.0;
const KINDS: [Str; 4] = [Str::new("diffuse"), Str::new("delay"), Str::new("detune"), Str::new("Haas")];

/// The top of "delay".
const LONGEST_MS: f32 = 40.0;
/// The four stages that smear the copy of the type "diffuse": the share of "delay" that each
/// holds the sound back by. Together they are all of it.
const STAGES: [f32; 4] = [0.42, 0.31, 0.17, 0.10];
/// How much of what a stage gives goes round it again.
const ROUND: f32 = 0.6;
/// The stretch of sound that the copy of the type "detune" is read from, in milliseconds.
const SHIFT_MS: f32 = 30.0;
/// Where the highs of the difference start.
const HIGHS_HZ: f32 = 4000.0;
/// The resonance at which the filter that keeps the bass in the middle has no bump.
const FLAT: f32 = 0.308;

/// Makes a sound wider: it adds a difference between the left and the right that the sound
/// did not have. What the two sides share is the middle, and what differs between them is
/// the side. Three of the four types make a side from the middle and leave the middle
/// alone, so the two sides added to one give the sound as it was.
pub struct Spread {
    rate: f32,
    stages: [DelayLine; 4],
    /// The middle, kept for the late copy.
    middle: DelayLine,
    /// The right side, kept for the type "Haas".
    right: DelayLine,
    shifter: Shifter,
    low: Filter,
    high: Band,
    /// The type that the lines hold the sound of.
    kind: f32,
    /// The spread, the width and the delay (in frames) now. The delay is 0 until the first
    /// sound.
    spread: f32,
    width: f32,
    delay: f32,
    glide: f32,
    slow_glide: f32,
}

impl Module for Spread {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.spread", "Stereo spread")
        .inputs(&[Port::stereo("in")])
        .outputs(&[Port::stereo("out")])
        .params(&[
            Param::new("spread", "", 0.0, 1.0, 0.5),
            Param::new("width", "", 0.0, 2.0, 1.0),
            Param::switch("type", &KINDS, 0),
            Param::new("delay", "ms", 1.0, LONGEST_MS, 12.0),
            Param::new("detune", "cents", 0.0, 25.0, 7.0),
            Param::new("mono below", "Hz", 20.0, 500.0, 120.0).exponential(),
            Param::new("side high gain", "dB", -12.0, 12.0, 0.0),
        ]);
    const HELP: Help = Help::new(
        "Makes a sound wider. It adds a difference between the left and the right that the sound did not have, so \
         it also widens a sound that is the same on both sides. With the types diffuse, delay and detune, the two \
         sides added to one (mono) give the sound as it was.",
        &[
            Str::new("How much of the made-up difference is added. At 0 there is none."),
            Str::new(
                "How loud the difference is that the sound has between its sides as it comes in. 0 is mono, 1 leaves \
                 it as it is, and 2 doubles it.",
            ),
            Str::new(
                "What the difference is made from. Diffuse: a copy of the sound that is smeared in time. Delay: a \
                 late copy, which sounds more hollow. Detune: a late copy at a pitch a little higher, which moves. \
                 Haas: the right side is late. That is the widest, but the two sides added to one do not give the \
                 sound as it was.",
            ),
            Str::new("How late the copy is, or how long it is smeared. With Haas, how late the right side is."),
            Str::new("How much higher the pitch of the copy is. Only the type detune uses it."),
            Str::new("Below this frequency the two sides are the same, so that the bass stays in the middle."),
            Str::new("Makes the highs of the difference louder or quieter. Louder highs at the sides sound more open."),
        ],
    );

    const LISTING: noot_module_api::Listing = noot_module_api::Listing::new(noot_module_api::group::MODULATION);

    fn new() -> Self {
        Self {
            rate: 0.0,
            stages: Default::default(),
            middle: Default::default(),
            right: Default::default(),
            shifter: Default::default(),
            low: Default::default(),
            high: Default::default(),
            kind: DIFFUSE,
            spread: 0.0,
            width: 0.0,
            delay: 0.0,
            glide: 0.0,
            slow_glide: 0.0,
        }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
        let room = (LONGEST_MS * 0.001 * self.rate) as usize + 4;
        self.stages = STAGES.map(|share| DelayLine::new((room as f32 * share) as usize + 4));
        self.middle = DelayLine::new(room);
        self.right = DelayLine::new(room);
        self.shifter = Shifter::new((SHIFT_MS * 0.001 * self.rate) as usize);
        self.glide = approach(20.0, self.rate);
        self.slow_glide = approach(50.0, self.rate);
    }

    fn process(&mut self, p: &mut Process) {
        let kind = p.params[KIND].round();
        if kind != self.kind {
            // The lines hold the sound of the type before.
            self.stages.iter_mut().for_each(DelayLine::clear);
            self.middle.clear();
            self.right.clear();
            self.shifter.clear();
            self.kind = kind;
        }
        let delay = p.params[DELAY] * self.rate / 1000.0;
        if self.delay == 0.0 {
            (self.spread, self.width, self.delay) = (p.params[SPREAD], p.params[WIDTH], delay);
        }
        self.low.set(p.params[MONO_BELOW], FLAT, self.rate);
        self.high.high_shelf(HIGHS_HZ, p.params[SIDE_HIGH_GAIN], self.rate);
        let higher = semitones(p.params[DETUNE] / 100.0);
        let (input, output) = (p.inputs.port(0), p.outputs.port(0));
        for i in 0..p.frames {
            self.spread += (p.params[SPREAD] - self.spread) * self.glide;
            self.width += (p.params[WIDTH] - self.width) * self.glide;
            self.delay += (delay - self.delay) * self.slow_glide;
            let (left, right) = (input[i], input[p.frames + i]);
            let (mut middle, mut side) = ((left + right) * 0.5, (left - right) * 0.5 * self.width);
            if kind == HAAS {
                let (left, right) = (middle + side, middle - side);
                let late = self.right.read(self.delay.max(1.0));
                self.right.write(right);
                let right = right + (late - right) * self.spread;
                (middle, side) = ((left + right) * 0.5, (left - right) * 0.5);
            } else {
                let made = if kind == DIFFUSE {
                    let mut smeared = middle;
                    for (line, share) in self.stages.iter_mut().zip(STAGES) {
                        // A whole number of frames: a place between two frames would take
                        // the highs off at every stage.
                        let late = line.tap(((self.delay * share).round() as usize).max(1));
                        let goes_in = smeared + ROUND * late;
                        line.write(goes_in);
                        smeared = late - ROUND * goes_in;
                    }
                    smeared
                } else {
                    let late = self.middle.read(self.delay.max(1.0));
                    self.middle.write(middle);
                    if kind == DETUNED { self.shifter.next(late, higher) } else { late }
                };
                // The made-up side adds to what each side holds. This keeps the sound about
                // as loud as it came in.
                let as_loud = 1.0 / (1.0 + self.spread * self.spread).sqrt();
                (middle, side) = (middle * as_loud, (side + made * self.spread) * as_loud);
            }
            let side = self.high.next(self.low.next(side)[HIGH]);
            output[i] = middle + side;
            output[p.frames + i] = middle - side;
        }
    }
}
