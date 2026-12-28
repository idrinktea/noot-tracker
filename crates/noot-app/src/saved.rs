//! Slots of saved settings (`part::SLOTS`). A routing matrix has them: its grid is saved to
//! a numbered slot, and its setting "slot" selects the slot that plays.

use crate::{Action, App, value_of};
use noot_doc::Id;
use noot_module_api::part;

impl App {
    /// For a kind of module with slots: the setting that selects a slot, and the settings
    /// that a slot keeps.
    pub fn slots_of(&self, kind: &str) -> Option<(usize, &'static [u32])> {
        let part = self.view_parts(kind).iter().find(|part| part.kind == part::SLOTS)?;
        let (switch, keeps) = part.params.as_slice().split_first()?;
        Some((*switch as usize, keeps))
    }

    /// The slot of a module that plays now, counted from 0, with what was saved to it: a
    /// value for each setting that a slot keeps. None while no slot is selected, and for an
    /// empty slot: the settings then play as they are set.
    pub fn slot_now(&self, module: Id) -> Option<(usize, &[f32])> {
        let m = self.doc.module(module)?;
        let (switch, _) = self.slots_of(&m.kind)?;
        let set = m.params.get(switch).copied().unwrap_or(0.0);
        // Where something moves the switch, the slot is the one that the module is given.
        // Where nothing does, it is the one of the project: the module hears of a change a
        // moment later.
        let moved = self.moved_by(module, switch).and_then(|_| self.moved(module, switch));
        let slot = (moved.unwrap_or(set).round() as usize).checked_sub(1)?;
        Some((slot, m.saved.get(slot)?.as_deref()?))
    }

    /// Where a setting stands while a slot plays that keeps it: what was saved to the slot.
    /// None for a setting that plays as it is set.
    pub fn saved_at(&self, module: Id, param: usize) -> Option<f32> {
        let (_, keeps) = self.slots_of(&self.doc.module(module)?.kind)?;
        let (_, saved) = self.slot_now(module)?;
        saved.get(keeps.iter().position(|kept| *kept as usize == param)?).copied()
    }

    /// For a change by hand to a setting that a slot keeps, while a slot plays: the switch of
    /// the slots, and what each setting takes from the slot before the change is made. None
    /// where a letter, a track or a modulator selects the slot: the hand cannot put that
    /// switch to off, so the slot plays on and the change is to the settings alone.
    pub(crate) fn taken_from_slot(&self, module: Id, param: usize) -> Option<(usize, Vec<(usize, f32)>)> {
        let (switch, keeps) = self.slots_of(&self.doc.module(module)?.kind)?;
        if self.moved_by(module, switch).is_some() {
            return None;
        }
        let (_, saved) = self.slot_now(module)?;
        let taken = keeps.iter().map(|kept| *kept as usize).zip(saved.iter().copied());
        keeps.contains(&(param as u32)).then(|| (switch, taken.collect()))
    }

    /// Does the action if it is one of the slots of saved settings. Hands it back if it is not.
    pub(crate) fn saved_action(&mut self, action: Action) -> Result<(), Action> {
        match action {
            Action::SaveSlot { module, slot } => self.save_slot(module, slot),
            Action::ClearSlot { module, slot } => {
                let label = format!("Clear slot {} of {}", slot + 1, self.module_name(module));
                self.edit(&label, |e| {
                    e.change_module(module, |m| {
                        if let Some(saved) = m.saved.get_mut(slot) {
                            *saved = None;
                        }
                        // Only the slots up to the last one with something in it are listed.
                        let kept = m.saved.iter().rposition(Option::is_some).map_or(0, |last| last + 1);
                        m.saved.truncate(kept);
                    })
                });
            }
            other => return Err(other),
        }
        Ok(())
    }

    /// Saves the settings as they stand now into a slot, and selects that slot: what plays
    /// is the same as before, and it is now in the slot.
    fn save_slot(&mut self, module: Id, slot: usize) {
        let Some(m) = self.doc.module(module) else { return };
        let Some((switch, keeps)) = self.slots_of(&m.kind) else { return };
        let Some(params) = self.descriptor(&m.kind).map(|d| d.params.as_slice()) else { return };
        if slot + 1 >= params[switch].labels.as_slice().len() {
            return;
        }
        let set = |param: &u32| m.params.get(*param as usize).copied().unwrap_or(params[*param as usize].default);
        let now = self.slot_now(module).map_or_else(|| keeps.iter().map(set).collect(), |(_, saved)| saved.to_vec());
        let name = m.name.clone();
        let saved = self.edit(&format!("Save {name} to slot {}", slot + 1), |e| {
            e.change_module(module, |m| {
                if m.saved.len() <= slot {
                    m.saved.resize(slot + 1, None);
                }
                m.saved[slot] = Some(now);
                *value_of(m, params, switch) = (slot + 1) as f32;
            })
        });
        if saved {
            self.status = format!("{name}: saved to slot {}", slot + 1);
        }
    }
}
