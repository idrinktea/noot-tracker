use noot_dsp::{Envelope as Adsr, Shape};
use noot_module_api::*;

/// The most notes that can be held at once. One more is not counted.
const KEYS: usize = 16;

/// A shape that each note starts: it rises, falls back to a level, stays there while the
/// note is held, and dies away when the last note is let go. It moves the parameters of
/// other modules. Its output is not sound: it runs from 0 to 1, or from 0 down to -1 where it
/// is set to inverse, and a control link reads it.
pub struct Envelope {
    rate: f32,
    shape: Adsr,
    /// The numbers of the notes that are held.
    held: [u32; KEYS],
    count: usize,
    /// How many frames ago the last note started, until the shape is let go.
    since: Option<u32>,
}

pub const ATTACK: usize = 0;
pub const DECAY: usize = 1;
pub const SUSTAIN: usize = 2;
pub const RELEASE: usize = 3;
pub const DEPTH: usize = 4;
pub const INVERSE: usize = 5;
pub const FIXED_RELEASE: usize = 6;
pub const RELEASE_AFTER: usize = 7;

impl Module for Envelope {
    const DESCRIPTOR: Descriptor = Descriptor::new("noot.envelope", "ADSR envelope")
        .outputs(&[Port { name: Str::new("out"), channels: 1 }])
        .params(&[
            Param::new("attack", "ms", 0.1, 5000.0, 10.0).exponential(),
            Param::new("decay", "ms", 1.0, 10_000.0, 200.0).exponential(),
            Param::new("sustain", "", 0.0, 1.0, 0.5),
            Param::new("release", "ms", 1.0, 10_000.0, 300.0).exponential(),
            Param::new("depth", "", 0.0, 1.0, 1.0),
            Param::switch("inverse", &[Str::new("off"), Str::new("on")], 0),
            Param::switch("fixed release", &[Str::new("off"), Str::new("on")], 0),
            Param::new("release after", "ms", 0.0, 1000.0, 100.0),
        ]);
    const HELP: Help = Help::new(
        "A shape that each note starts: it rises, falls back to a level, stays there while the note is held, and \
         dies away when the note is let go. Drag from its output to a knob, and the knob moves with the shape. \
         To have the notes of another module start it, draw a note link to it from that module. It can have a \
         pattern of its own too, and the note keys play it. Switch on inverse to push a knob down: with the \
         notes of a synth, and a link to the cutoff of a filter on the drums, the drums get duller at each note, and make room for it. \
         Switch on fixed release to give every note the same length: the shape then dies away a set time after \
         each note starts, however long the note is held.",
        &[
            Str::new("How long it takes to rise to the top when a note starts."),
            Str::new("How long it takes to fall from the top to the sustain level."),
            Str::new("The level it stays at for as long as a note is held."),
            Str::new("How long it takes to die away after the last note is let go."),
            Str::new("How far the shape goes. At the bottom it moves nothing."),
            Str::new("On turns the shape upside down: a note moves the knob down from where it is set, and not up."),
            Str::new(
                "On gives every note the same length: the shape does not wait for the note to be let go, and starts to die away when the time of release after is over.",
            ),
            Str::new(
                "With fixed release on: how long after the start of a note the shape starts to die away. A time shorter than the attack cuts the attack short.",
            ),
        ],
    );

    const LISTING: Listing = Listing::new(group::NOTE_MODULATOR);
    const PARTS: &'static [Part] = &[
        Part::envelope("shape", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
        Part::group("shape", &[ATTACK as u32, DECAY as u32, SUSTAIN as u32, RELEASE as u32]),
        Part::group("fixed release", &[FIXED_RELEASE as u32, RELEASE_AFTER as u32]),
        Part::wave("out"),
    ];

    fn new() -> Self {
        Self { rate: 48_000.0, shape: Adsr::default(), held: [0; KEYS], count: 0, since: None }
    }

    fn activate(&mut self, sample_rate: f64, _max_frames: usize) {
        self.rate = sample_rate as f32;
    }

    fn process(&mut self, p: &mut Process) {
        let shape = Shape::new(p.params[ATTACK], p.params[DECAY], p.params[SUSTAIN], p.params[RELEASE], self.rate);
        let depth = p.params[DEPTH] * if p.params[INVERSE] >= 0.5 { -1.0 } else { 1.0 };
        let fixed = p.params[FIXED_RELEASE] >= 0.5;
        let after = (p.params[RELEASE_AFTER] * 0.001 * self.rate).round() as u32;
        let mut events = p.events.iter().peekable();
        for (frame, out) in p.outputs.port(0).iter_mut().enumerate() {
            while let Some(e) = events.next_if(|e| e.offset as usize <= frame) {
                self.event(e, fixed);
            }
            match &mut self.since {
                Some(since) if fixed && *since >= after => self.let_go(),
                Some(since) => *since = since.saturating_add(1),
                None => {}
            }
            *out = self.shape.next(&shape) * depth;
        }
    }
}

impl Envelope {
    /// With a fixed release, the end of a note does not let the shape go: the clock does.
    fn event(&mut self, e: &Event, fixed: bool) {
        match e.kind {
            NOTE_ON => {
                if self.count < KEYS {
                    self.held[self.count] = e.note;
                    self.count += 1;
                }
                self.shape.on();
                self.since = Some(0);
            }
            NOTE_OFF | NOTE_CUT => {
                if let Some(at) = self.held[..self.count].iter().position(|note| *note == e.note) {
                    self.held.copy_within(at + 1..self.count, at);
                    self.count -= 1;
                }
                if self.count == 0 && !fixed {
                    self.let_go();
                }
            }
            ALL_NOTES_OFF => {
                self.count = 0;
                self.let_go();
            }
            _ => {}
        }
    }

    fn let_go(&mut self) {
        self.shape.off();
        self.since = None;
    }
}
