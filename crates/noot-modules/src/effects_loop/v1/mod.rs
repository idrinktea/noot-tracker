use noot_dsp::approach;
use noot_module_api::*;
use std::f32::consts::FRAC_PI_2;

pub const A_B: usize = 0;
pub const DRY_WET: usize = 1;
pub const CUT: usize = 2;

/// The inputs: the two sounds it fades between, what comes back from the main effects, and
/// what comes back from the effects of the dry sound.
pub const IN_A: usize = 0;
pub const IN_B: usize = 1;
pub const RETURN: usize = 2;
pub const DRY_RETURN: usize = 3;
/// The outputs: the mix, what goes to the main effects, and what goes to the effects of the
/// dry sound.
pub const OUT: usize = 0;
pub const SEND: usize = 1;
pub const DRY_SEND: usize = 2;

const OFF_ON: [Str; 2] = [Str::new("off"), Str::new("on")];
/// How long a move of the pad takes to be heard in full, and a press of the button, in ms.
const GLIDE_MS: f32 = 20.0;
const CUT_MS: f32 = 5.0;

/// Sends a sound out to other modules, and mixes what comes back from them with it.
pub struct EffectsLoop {
    /// Where the fade between the inputs, the fade from dry to wet and the cut are now. Not
    /// numbers until the first sound.
    now: [f32; 3],
    glide: f32,
    cut: f32,
    /// How much of the dry sound is what comes back at the dry return: 1 with a link to it,
    /// and 0 with none.
    dry_way: f32,
    /// The dry sound of the last second or so, left and right, in a ring.
    kept: Box<[[f32; 2]]>,
    /// Where in the ring the next frame goes.
    at: usize,
    /// How many frames the program holds back what comes back: the longest chunk.
    chunk: usize,
}

impl Module for EffectsLoop {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.effects_loop", "Effects loop")
        .inputs(&[Port::stereo("in a"), Port::stereo("in b"), Port::stereo("main return"), Port::stereo("dry return")])
        .outputs(&[Port::stereo("out"), Port::stereo("main send"), Port::stereo("dry send")])
        .params(&[
            Param::new("a/b", "", 0.0, 1.0, 0.0),
            Param::new("dry/wet", "", 0.0, 1.0, 0.0),
            Param::switch("cut/fx", &OFF_ON, 0),
        ]);
    const HELP: Help = Help::new(
        "Sends a sound out through other modules and mixes what comes back with it. It has two ways round. The \
         main way is for the effects that are mixed in: link the output \"main send\" to the first effect, and \
         the last effect to the input \"main return\". The dry way is for effects on the dry sound itself: link \
         the output \"dry send\" to the first of them, and the last to the input \"dry return\". With no link to \
         \"dry return\", the dry sound is the sound as it came in. On its box in the graph, the ways are the \
         rings under the box: \"DRY FX\" at the left and \"MAIN FX\" at the right. At each, the arrow at the \
         send points away from the box, and the arrow at the return points to it. These are the only places \
         where links can go round in a loop. Drag the \
         dot in the pad: across fades from input A to input B, and up fades from the \
         dry sound to what comes back from the main effects. With one input linked, across is its volume. Hold \
         the button to cut the input and hear only what comes back from the main effects: an echo or a reverb \
         then rings out alone. The output is one chunk of 64 frames late, and the program lines the other sounds \
         up with it.",
        &[
            Str::new(
                "Which input is heard and sent out: input A at 0 %, input B at 100 %, and both in between. With only one input linked it is the volume of that input. In the pad this is left to right.",
            ),
            Str::new(
                "How much of the output is what comes back at the main return. At 0 % the output is the dry sound alone: the sound as it came in or, with a link to the dry return, what comes back there. At 100 % it is only what comes back at the main return. In the pad this is bottom to top.",
            ),
            Str::new(
                "On while the button is held: nothing new is sent to the main effects, and the output is only what comes back from them. The dry sound still goes out by the dry send, so its effects go on as they were. The button does not move the other two settings, so they can be changed while it is held, for when it is let go.",
            ),
        ],
    );

    const LISTING: Listing = Listing::new(group::LIVE);

    const PARTS: &'static [Part] =
        &[Part::pad("inputs and effects", &[A_B as u32, DRY_WET as u32]), Part::hold("hold to cut", &[CUT as u32])];

    fn new() -> Self {
        Self { now: [f32::NAN; 3], glide: 0.0, cut: 0.0, dry_way: 0.0, kept: Default::default(), at: 0, chunk: 0 }
    }

    #[allow(clippy::disallowed_macros)]
    fn activate(&mut self, sample_rate: f64, max_frames: usize) {
        self.glide = approach(GLIDE_MS, sample_rate as f32);
        self.cut = approach(CUT_MS, sample_rate as f32);
        self.chunk = max_frames;
        self.kept = vec![[0.0; 2]; sample_rate as usize + max_frames + 1].into();
    }

    fn process(&mut self, p: &mut Process) {
        let set = [p.params[A_B], p.params[DRY_WET], (p.params[CUT] >= 0.5) as u8 as f32];
        let dry_way = (p.linked >> DRY_RETURN & 1) as f32;
        if self.now[0].is_nan() {
            (self.now, self.dry_way) = (set, dry_way);
        }
        // The dry sound waits as long as what comes back took: the chunk that the program
        // holds it, and what the effects are late by themselves.
        let room = self.kept.len();
        let held = (self.chunk + p.behind).min(room - 1);
        for i in 0..p.frames {
            self.now[A_B] += (set[A_B] - self.now[A_B]) * self.glide;
            self.now[DRY_WET] += (set[DRY_WET] - self.now[DRY_WET]) * self.glide;
            self.now[CUT] += (set[CUT] - self.now[CUT]) * self.cut;
            self.dry_way += (dry_way - self.dry_way) * self.cut;
            let [across, up, cut] = self.now;
            // As loud in the middle as at either end, for two sounds that are not alike.
            let (a, b) = ((across * FRAC_PI_2).cos(), (across * FRAC_PI_2).sin());
            let (in_a, in_b) = (p.inputs.port(IN_A), p.inputs.port(IN_B));
            let dry = [in_a[i] * a + in_b[i] * b, in_a[p.frames + i] * a + in_b[p.frames + i] * b];
            let send = p.outputs.port(SEND);
            (send[i], send[p.frames + i]) = (dry[0] * (1.0 - cut), dry[1] * (1.0 - cut));
            // The effects of the dry sound are sent it whole, also while the button is held.
            let send = p.outputs.port(DRY_SEND);
            (send[i], send[p.frames + i]) = (dry[0], dry[1]);

            self.kept[self.at] = dry;
            let dry = self.kept[(self.at + room - held) % room];
            self.at = (self.at + 1) % room;
            // With a link to the dry return, what comes back there is the dry sound.
            let back = p.inputs.port(DRY_RETURN);
            let dry = [0, 1].map(|side| dry[side] + (back[side * p.frames + i] - dry[side]) * self.dry_way);
            // The button takes the output all the way to what comes back from the main effects.
            let wet = up + (1.0 - up) * cut;
            let back = p.inputs.port(RETURN);
            let back = [back[i], back[p.frames + i]];
            let output = p.outputs.port(OUT);
            output[i] = dry[0] + (back[0] - dry[0]) * wet;
            output[p.frames + i] = dry[1] + (back[1] - dry[1]) * wet;
        }
    }

    fn latency(&self) -> usize {
        self.chunk
    }
}
