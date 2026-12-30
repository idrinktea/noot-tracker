//! "Send to slots": copies of the selection or of slices of the sample in the sample editor
//! go into the slots of a module.

use crate::history::counted;
use crate::sample::{channels, part_of, remade, scaled};
use crate::{App, SLICER};
use noot_core::Sample;
use noot_doc::{Id, Module, SampleRef};
use noot_storage::StoredSample;
use std::ops::Range;
use std::sync::Arc;

/// What a send sends: the selection, the picked slices, or every slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sent {
    Selection,
    Picked,
    All,
}

/// Where a send goes to: a module of the project, or a new module of a kind.
#[derive(Clone, Debug, PartialEq)]
pub enum SendTo {
    Module(Id),
    New(String),
}

/// The kinds of module that a send can make.
pub const SEND_KINDS: [&str; 4] = ["noot.sampler", SLICER, crate::CLIP_PLAYER, "noot.granular"];

/// How long the fade at each end of a piece is, in seconds.
const FADE: f64 = 0.002;

/// The dialog "Send to slots": what goes where.
#[derive(Clone, Debug, PartialEq)]
pub struct Sending {
    pub what: Sent,
    pub to: SendTo,
    /// The first slot that takes a piece.
    pub first: usize,
    /// Slots that have a sample are passed over.
    pub only_free: bool,
    /// For a beat slicer: the pieces go into one slot, one after the other, with a slice
    /// marker where each but the first begins.
    pub one_slot: bool,
    /// Each piece gets a short fade at each end, so that it does not click.
    pub fade: bool,
}

/// What a send will do, for the dialog to show.
#[derive(Clone, Debug, PartialEq)]
pub struct SendPlan {
    /// The frames of each piece in the sample, and the name that its copy gets. A sample
    /// with stems gives each piece once for each lane that is ticked, lane after lane.
    pub pieces: Vec<(String, Range<usize>)>,
    /// The lanes that the pieces are cut from, each with its name: lane 0 is the sample
    /// itself, lane 1 its first stem.
    pub lanes: Vec<(usize, String)>,
    /// How many samples the pieces make: one for each, or one for all of them.
    pub samples: usize,
    /// Each slot of the module: the name of the sample that it has, and which of the new
    /// samples it takes.
    pub slots: Vec<(Option<String>, Option<usize>)>,
    /// How many of the new samples have no slot to go to.
    pub left_over: usize,
}

/// Pieces one after the other, as one sample.
fn joined(pieces: &[Sample]) -> Sample {
    let mut channel = 0;
    remade(&pieces[0], |_| {
        let all = pieces.iter().flat_map(|piece| channels(piece).nth(channel).unwrap_or(&[]).to_vec()).collect();
        channel += 1;
        all
    })
}

/// A piece with a short fade at each end.
fn faded(piece: Sample) -> Sample {
    let frames = piece.frames();
    let length = ((FADE * piece.rate) as usize).min(frames / 2);
    let (start, end) = (0..length, frames - length..frames);
    let piece = scaled(&piece, std::slice::from_ref(&start), |i, length| i as f32 / length as f32);
    scaled(&piece, std::slice::from_ref(&end), |i, length| 1.0 - (i + 1) as f32 / length as f32)
}

impl App {
    /// The modules that load a sample, in the order of the project.
    pub fn sample_modules(&self) -> Vec<Id> {
        let loads = |m: &&Arc<Module>| {
            !(m.samples.is_empty()
                || self.plays_sound_fonts(m.id)
                || self.plays_files(m.id)
                || self.sings_with_a_bank(m.id))
        };
        self.doc.modules.iter().filter(loads).map(|m| m.id).collect()
    }

    /// The name of the sample in each slot of what a send can go to.
    pub fn sample_slots_of(&self, to: &SendTo) -> Vec<Option<String>> {
        match to {
            SendTo::Module(id) => self.doc.module(*id).map_or(Vec::new(), |m| {
                m.samples.iter().map(|slot| slot.as_ref().map(|sample| sample.name.clone())).collect()
            }),
            SendTo::New(kind) => vec![None; self.descriptor(kind).map_or(0, |d| d.sample_slots as usize)],
        }
    }

    /// A send to a beat slicer can put all of its pieces into one slot.
    pub fn sends_to_a_slicer(&self, to: &SendTo) -> bool {
        match to {
            SendTo::Module(id) => self.doc.module(*id).is_some_and(|m| m.kind == SLICER),
            SendTo::New(kind) => kind == SLICER,
        }
    }

    /// Opens the dialog on what is selected or picked now, for the module of the sample or
    /// the first module that loads one.
    pub(crate) fn show_send(&mut self, show: bool) {
        self.view.send = None;
        let (Some(view), true) = (&self.view.sample, show && self.sample_in_editor().is_some()) else { return };
        let what = match (view.selection.0 < view.selection.1, view.slices.is_empty()) {
            (true, _) => Sent::Selection,
            (false, false) => Sent::Picked,
            (false, true) => Sent::All,
        };
        let module = view.place.module().or_else(|| self.sample_modules().first().copied());
        let to = module.map_or(SendTo::New(SEND_KINDS[0].into()), SendTo::Module);
        let first = self.sample_slots_of(&to).iter().position(Option::is_none).unwrap_or(0);
        self.view.send = Some(Sending { what, to, first, only_free: true, one_slot: false, fade: true });
    }

    /// Changes what the dialog says. A new module to send to starts at its first free slot.
    pub(crate) fn set_send(&mut self, mut sending: Sending) {
        let Some(old) = &self.view.send else { return };
        let slots = self.sample_slots_of(&sending.to);
        if sending.to != old.to {
            sending.first = slots.iter().position(Option::is_none).unwrap_or(0);
        }
        sending.first = sending.first.min(slots.len().saturating_sub(1));
        sending.one_slot &= self.sends_to_a_slicer(&sending.to);
        self.view.send = Some(sending);
    }

    /// Sends the selection to a module, as a drag of it to the list of samples does: into
    /// the slot that is named, or into the first free slot.
    pub(crate) fn drop_selection(&mut self, module: Id, slot: Option<usize>) {
        let to = SendTo::Module(module);
        let Some(first) = slot.or_else(|| self.sample_slots_of(&to).iter().position(Option::is_none)) else {
            self.status = format!("No slot of {} is free", self.module_name(module));
            return;
        };
        self.view.send =
            Some(Sending { what: Sent::Selection, to, first, only_free: false, one_slot: false, fade: true });
        self.send_now();
        self.view.send = None;
    }

    /// What the send of the dialog will do.
    pub fn send_plan(&self) -> Option<SendPlan> {
        let (view, sending) = (self.view.sample.as_ref()?, self.view.send.as_ref()?);
        let (wanted, sound) = self.sample_in_editor()?;
        let stem = wanted.name.rsplit_once('.').map_or(wanted.name.as_str(), |(stem, _)| stem);
        // A piece that starts on a beat of a sample with a tempo is named by its bar.
        let lines = wanted.grid.as_ref().map(|grid| (grid, grid.lines(sound.rate, sound.frames())));
        let on_a_beat = |frame: usize| {
            let (grid, lines) = lines.as_ref()?;
            Some(grid.name_of(noot_doc::Grid::beat_at(lines, frame)?))
        };
        let slice = |n: usize| {
            let start = if n == 0 { 0 } else { wanted.slices[n - 1] as usize };
            let name = on_a_beat(start).unwrap_or((n + 1).to_string());
            (Some(name), start..wanted.slices.get(n).map_or(sound.frames(), |at| *at as usize))
        };
        let (a, b) = view.selection;
        let mut picked = view.slices.clone();
        picked.sort_unstable();
        // The frames of each piece, and what its name says of where it is from.
        let times: Vec<(Option<String>, Range<usize>)> = match sending.what {
            Sent::Selection if a < b => vec![(Some(on_a_beat(a).unwrap_or("selection".into())), a..b)],
            Sent::Selection => Vec::new(),
            Sent::Picked => picked.into_iter().map(slice).collect(),
            // A sample with no marker is one slice: all of it, under its own name.
            Sent::All if wanted.slices.is_empty() => vec![(None, 0..sound.frames())],
            Sent::All => (0..=wanted.slices.len()).map(slice).collect(),
        };
        // A sample with stems sends from the lanes that are ticked. The name of a piece of a
        // stem says which stem.
        let stems = self.stems_in_editor();
        let ticked = |lane: &usize| stems.is_empty() || view.lanes.get(*lane).is_some_and(|lane| lane.tick);
        let lane_name = |lane: usize| if lane == 0 { "Mix".to_string() } else { stems[lane - 1].name.clone() };
        let lanes: Vec<(usize, String)> =
            (0..=stems.len()).filter(ticked).map(|lane| (lane, lane_name(lane))).collect();
        let named = |lane: &(usize, String), what: &Option<String>| {
            let of_lane = if lane.0 == 0 { String::new() } else { format!(" - {}", lane.1) };
            let of_place = what.as_ref().map_or(String::new(), |what| format!(" - {what}"));
            format!("{stem}{of_lane}{of_place}")
        };
        let pieces: Vec<(String, Range<usize>)> = lanes
            .iter()
            .flat_map(|lane| times.iter().map(move |(what, frames)| (named(lane, what), frames.clone())))
            .collect();
        let names = self.sample_slots_of(&sending.to);
        // In one slot, the pieces of each lane are one sample.
        let samples = if sending.one_slot { lanes.len().min(pieces.len()) } else { pieces.len() };
        let free = |slot: &usize| !sending.only_free || names[*slot].is_none();
        let takes: Vec<usize> = (sending.first..names.len()).filter(free).take(samples).collect();
        let take = |slot: usize| takes.iter().position(|at| *at == slot);
        let slots = names.iter().enumerate().map(|(slot, name)| (name.clone(), take(slot))).collect();
        Some(SendPlan { pieces, lanes, samples, slots, left_over: samples - takes.len() })
    }

    /// Keeps a sound that was made here with the project. Returns what a slot says of it.
    fn keep_sound(&mut self, name: String, sound: &Sample, slices: Vec<u32>) -> SampleRef {
        let bytes = noot_storage::encode(sound);
        let hash = noot_storage::hash(&bytes);
        // What is kept in memory is what the file gives back.
        let new = noot_storage::decode(&bytes).expect("it was written a moment ago");
        self.samples.insert(hash.clone(), Arc::new(new));
        if !self.unsaved.iter().any(|sample| sample.hash == hash) {
            self.unsaved.push(Arc::new(StoredSample { hash: hash.clone(), name: name.clone(), bytes }));
        }
        SampleRef { hash, name, slices, ..Default::default() }
    }

    /// Does what the dialog says, as one step. The sample that is cut stays as it is.
    pub(crate) fn send_now(&mut self) {
        let (Some(sending), Some(plan)) = (self.view.send.clone(), self.send_plan()) else { return };
        let Some((wanted, sound)) = self.sample_in_editor().map(|(wanted, sound)| (wanted.clone(), sound.clone()))
        else {
            return;
        };
        let selection = sending.what == Sent::Selection;
        if plan.lanes.is_empty() {
            self.status = "Tick a lane first: a send takes its pieces from the lanes that are ticked".into();
            return;
        }
        // How many pieces each lane gives.
        let times = plan.pieces.len() / plan.lanes.len();
        if plan.pieces.is_empty() {
            self.status = match sending.what {
                Sent::Selection => "Select a part of the sample first".into(),
                _ => "Click the slices that are to be sent first".into(),
            };
            return;
        }
        if plan.left_over > 0 {
            self.status = match ((selection || sending.one_slot) && plan.lanes.len() == 1, plan.lanes.len()) {
                (true, _) => "No slot is left for it".into(),
                (false, 1) => format!("No slot is left for {}", counted(plan.left_over, "slice")),
                (false, _) => format!("No slot is left for {}", counted(plan.left_over, "sample")),
            };
            return;
        }
        // The sound of each lane that gives pieces.
        let stems = self.stems_in_editor();
        let sound_of = |lane: usize| match lane {
            0 => Some(sound.clone()),
            stem => self.samples.get(&stems[stem - 1].hash).cloned(),
        };
        let Some(sounds) = plan.lanes.iter().map(|(lane, _)| sound_of(*lane)).collect::<Option<Vec<_>>>() else {
            return;
        };
        let cut = |(piece, (_, frames)): (usize, &(String, Range<usize>))| {
            let piece = part_of(&sounds[piece / times], frames.clone());
            if sending.fade { faded(piece) } else { piece }
        };
        let cuts: Vec<Sample> = plan.pieces.iter().enumerate().map(cut).collect();
        let stem = wanted.name.rsplit_once('.').map_or(wanted.name.as_str(), |(stem, _)| stem);
        let new: Vec<SampleRef> = if sending.one_slot {
            // Each lane is one sample, with a marker where each piece but the first begins.
            let mut made = Vec::new();
            for ((lane, lane_name), cuts) in plan.lanes.iter().zip(cuts.chunks(times)) {
                let mut at = 0;
                let ends = cuts.iter().map(|piece| {
                    at += piece.frames() as u32;
                    at
                });
                let markers: Vec<u32> = ends.take(cuts.len() - 1).collect();
                let of_lane = if *lane == 0 { String::new() } else { format!(" - {lane_name}") };
                let first = made.len() * times;
                let name = if times == 1 { plan.pieces[first].0.clone() } else { format!("{stem}{of_lane} - slices") };
                made.push(self.keep_sound(name, &joined(cuts), markers));
            }
            made
        } else {
            let named = plan.pieces.iter().zip(&cuts);
            named.map(|((name, _), piece)| self.keep_sound(name.clone(), piece, Vec::new())).collect()
        };
        let slot_of = |sample: usize| plan.slots.iter().position(|(_, takes)| *takes == Some(sample));
        let made: Vec<(usize, SampleRef)> =
            new.into_iter().enumerate().map(|(n, sample)| (slot_of(n).expect("each has a slot"), sample)).collect();
        let (first, last) = (made[0].0 + 1, made[made.len() - 1].0 + 1);
        // What goes, as the step of undo says it and as the status line says it.
        let (what, they_are) = match (selection, times) {
            (true, _) => ("the selection".to_string(), "The selection is".to_string()),
            (false, 1) => ("a slice".to_string(), "The slice is".to_string()),
            (false, n) => (format!("{n} slices"), format!("The {n} slices are")),
        };
        // From which lanes, when it is not from the sample itself alone.
        let from = match &plan.lanes[..] {
            [(0, _)] => String::new(),
            [(_, lane)] => format!(" of the lane {lane}"),
            lanes => format!(" of {} lanes", lanes.len()),
        };
        let (what, they_are) = match they_are.rsplit_once(' ') {
            Some((they, are)) => (format!("{what}{from}"), format!("{they}{from} {are}")),
            None => (what, they_are),
        };
        let slots = if first == last { format!("slot {first}") } else { format!("slots {first} to {last}") };
        let sent = match &sending.to {
            SendTo::Module(id) => {
                // A recording of a voice is taken to be in the tempo of the song.
                let sung_at = self.sung_at(*id);
                if self.sings_again(*id) {
                    made.iter().filter_map(|(_, sample)| self.samples.get(&sample.hash)).for_each(|sound| {
                        noot_engine::find_notes(sound);
                    });
                }
                let name = self.module_name(*id);
                let fill = |m: &mut Module| {
                    made.into_iter().for_each(|(slot, sample)| m.samples[slot] = Some(sample));
                    if let Some((param, tempo)) = sung_at {
                        m.params[param] = tempo;
                        (m.by_hand, m.cuts) = (Vec::new(), Vec::new());
                    }
                };
                self.edit(&format!("Send {what} to {name}"), |e| e.change_module(*id, fill)).then_some(name)
            }
            SendTo::New(kind) => {
                // Below everything that is there.
                let lowest = self.doc.modules.iter().map(|m| m.pos[1]).fold(0.0, f32::max);
                let label = |name: &str| format!("Send {what} to a new module, {name}");
                let fill = |m: &mut Module| made.into_iter().for_each(|(slot, sample)| m.samples[slot] = Some(sample));
                let id = self.add_filled(kind, [80.0, lowest + 140.0], label, fill);
                id.map(|id| self.module_name(id))
            }
        };
        let Some(name) = sent else { return };
        self.view.send = None;
        self.status = format!("{they_are} in {slots} of {name}");
    }
}
