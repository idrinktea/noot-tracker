//! The slots of a routing matrix. The grid is saved to a numbered slot, and the setting
//! "slot" selects the slot that plays in the place of the grid.

mod common;

use common::*;
use noot_app::{Action, Selected};
use noot_doc::{Id, ParamRef};
use noot_modules::matrix;

/// The level of the first input at the first output, and at the second.
const TO_A: usize = matrix::LEVEL;
const TO_B: usize = matrix::LEVEL + 1;

/// A sine with a key held, which goes into the first input of a routing matrix. Only the
/// first output of the matrix is heard. Returns the studio and the matrix.
fn a_sine_through_a_matrix() -> (Studio, Id) {
    let mut studio = Studio::new();
    let sine = studio.add("noot.sine");
    let ways = studio.add_wired("noot.matrix");
    studio.run(Action::AddLink { from: sine, to: ways });
    studio.run(Action::Select(Selected::Module(sine)));
    studio.settle();
    studio.live.key(0, true);
    (studio, ways)
}

fn set(studio: &mut Studio, module: Id, param: usize, value: f32) {
    studio.run(Action::SetParam { module, param, value, done: true });
}

fn setting(studio: &Studio, module: Id, param: usize) -> f32 {
    studio.app.doc().module(module).unwrap().params[param]
}

/// What was saved to a slot, counted from 0: the levels of the first input at the first two
/// outputs. None for an empty slot.
fn saved(studio: &Studio, ways: Id, slot: usize) -> Option<[f32; 2]> {
    let saved = studio.app.doc().module(ways).unwrap().saved.get(slot).cloned().flatten()?;
    Some([saved[0], saved[1]])
}

/// Whether the sine is heard, once a change has faded.
fn heard(studio: &mut Studio) -> bool {
    studio.settle();
    peak(&studio.sound(4800)) > 0.05
}

#[test]
fn a_saved_slot_plays_in_the_place_of_the_grid_while_the_switch_selects_it() {
    let (mut studio, ways) = a_sine_through_a_matrix();
    assert!(heard(&mut studio), "a new matrix sends every input to its first output");

    // The grid as it is goes into the first slot, and that slot is selected.
    studio.run(Action::SaveSlot { module: ways, slot: 0 });
    assert_eq!(studio.app.status, "Routing matrix: saved to slot 1");
    assert_eq!(studio.app.undo_label(), Some("Save Routing matrix to slot 1"));
    assert_eq!((saved(&studio, ways, 0), setting(&studio, ways, matrix::SLOT)), (Some([100.0, 0.0]), 1.0));
    assert!(heard(&mut studio), "what plays is the same as before");

    // With the switch at off the grid plays. It is set to send the sine nowhere.
    set(&mut studio, ways, matrix::SLOT, 0.0);
    set(&mut studio, ways, TO_A, 0.0);
    assert!(!heard(&mut studio));

    // The first slot still has the sine at the first output. The grid stays as it is set.
    set(&mut studio, ways, matrix::SLOT, 1.0);
    assert!(heard(&mut studio));
    assert_eq!(setting(&studio, ways, TO_A), 0.0);
    assert_eq!(studio.app.saved_at(ways, TO_A), Some(100.0), "the grid shows what the slot holds");

    // An empty slot changes nothing: the grid plays.
    set(&mut studio, ways, matrix::SLOT, 2.0);
    assert!(!heard(&mut studio));
    assert!(studio.app.slot_now(ways).is_none() && studio.app.saved_at(ways, TO_A).is_none());
}

#[test]
fn a_change_to_the_grid_while_a_slot_plays_goes_into_the_grid_and_the_slot_stays_as_it_was_saved() {
    let (mut studio, ways) = a_sine_through_a_matrix();
    studio.run(Action::SaveSlot { module: ways, slot: 2 });
    // The grid is set another way, and then the third slot is selected again.
    set(&mut studio, ways, TO_A, 0.0);
    assert_eq!(setting(&studio, ways, matrix::SLOT), 0.0, "a change to the grid puts the switch at off");
    set(&mut studio, ways, matrix::SLOT, 3.0);

    // A square is changed while the slot plays. The grid takes what the slot holds, and
    // then the change: so the sound changes by that square alone.
    set(&mut studio, ways, TO_B, 50.0);
    assert_eq!((setting(&studio, ways, TO_A), setting(&studio, ways, TO_B)), (100.0, 50.0));
    assert_eq!(setting(&studio, ways, matrix::SLOT), 0.0);
    assert_eq!(saved(&studio, ways, 2), Some([100.0, 0.0]), "the slot is as it was saved");
    assert!(heard(&mut studio));

    // It is one step to undo.
    studio.keys(&["Ctrl+Z"]);
    assert_eq!((setting(&studio, ways, TO_A), setting(&studio, ways, TO_B)), (0.0, 0.0));
    assert_eq!(setting(&studio, ways, matrix::SLOT), 3.0);
}

#[test]
fn a_slot_is_saved_over_copied_and_cleared() {
    let (mut studio, ways) = a_sine_through_a_matrix();
    studio.run(Action::SaveSlot { module: ways, slot: 0 });
    // What plays is what is saved: with the first slot selected, that is the first slot.
    set(&mut studio, ways, matrix::SLOT, 0.0);
    set(&mut studio, ways, TO_A, 0.0);
    set(&mut studio, ways, matrix::SLOT, 1.0);
    studio.run(Action::SaveSlot { module: ways, slot: 4 });
    assert_eq!(saved(&studio, ways, 4), Some([100.0, 0.0]), "a copy of the first slot, not of the grid");
    assert_eq!(setting(&studio, ways, matrix::SLOT), 5.0);

    // The grid is saved over the first slot.
    set(&mut studio, ways, matrix::SLOT, 0.0);
    set(&mut studio, ways, TO_A, 0.0);
    studio.run(Action::SaveSlot { module: ways, slot: 0 });
    assert_eq!(saved(&studio, ways, 0), Some([0.0, 0.0]));

    // A slot that is cleared is empty. The grid plays while the switch is at it.
    set(&mut studio, ways, matrix::SLOT, 5.0);
    assert!(heard(&mut studio));
    studio.run(Action::ClearSlot { module: ways, slot: 4 });
    assert_eq!(studio.app.undo_label(), Some("Clear slot 5 of Routing matrix"));
    assert_eq!(saved(&studio, ways, 4), None);
    assert!(!heard(&mut studio));
    assert_eq!(studio.app.doc().module(ways).unwrap().saved.len(), 1, "no empty slots are kept after the last");

    // There are eight slots, and no more.
    studio.run(Action::SaveSlot { module: ways, slot: 8 });
    assert_eq!(saved(&studio, ways, 8), None);
}

#[test]
fn a_letter_moves_the_switch_of_the_slots_and_so_changes_the_whole_grid_in_one_step() {
    let (mut studio, ways) = a_sine_through_a_matrix();
    // The sine is heard from the eighth slot, and not from the grid.
    studio.run(Action::SaveSlot { module: ways, slot: 7 });
    set(&mut studio, ways, TO_A, 0.0);
    assert!(!heard(&mut studio));

    let slot = ParamRef { module: ways, param: matrix::SLOT };
    studio.run(Action::AssignLetter { letter: 'A', target: slot, alone: false });
    // The value of a cell is the number of the slot: 08 is the eighth, and 00 is off.
    studio.run(Action::TryLetter { letter: 'A', value: 0x08 });
    assert_eq!(studio.app.status, "A at 08: Routing matrix slot 8");
    assert!(heard(&mut studio));
    assert_eq!(setting(&studio, ways, matrix::SLOT), 0.0, "the switch is not turned in the project");
    assert_eq!(studio.app.slot_now(ways).map(|(slot, _)| slot), Some(7), "and the grid shows the slot that plays");

    studio.run(Action::TryLetter { letter: 'A', value: 0x00 });
    assert!(!heard(&mut studio));
    assert!(studio.app.slot_now(ways).is_none());
}

#[test]
fn a_change_to_the_grid_while_a_letter_selects_a_slot_is_kept_in_the_grid_and_the_slot_plays_on() {
    let (mut studio, ways) = a_sine_through_a_matrix();
    // The sine is heard from the eighth slot, and not from the grid. A letter selects the slot.
    studio.run(Action::SaveSlot { module: ways, slot: 7 });
    set(&mut studio, ways, TO_A, 0.0);
    assert!(!heard(&mut studio));
    let slot = ParamRef { module: ways, param: matrix::SLOT };
    studio.run(Action::AssignLetter { letter: 'A', target: slot, alone: false });
    studio.run(Action::TryLetter { letter: 'A', value: 0x08 });
    assert!(heard(&mut studio));

    // Two squares are changed by hand, one after the other. The hand cannot put the switch
    // to off, because the letter has it. So both changes go into the grid as it is.
    set(&mut studio, ways, TO_B, 50.0);
    assert_eq!(
        studio.app.status,
        "Slot 8 of Routing matrix plays: the change is kept, and is heard when no slot plays"
    );
    set(&mut studio, ways, TO_B + 1, 75.0);
    let grid = [TO_A, TO_B, TO_B + 1].map(|square| setting(&studio, ways, square));
    assert_eq!(grid, [0.0, 50.0, 75.0], "the first change is still there after the second");
    assert_eq!(saved(&studio, ways, 7), Some([100.0, 0.0]), "the slot is as it was saved");
    assert!(heard(&mut studio), "and the slot plays on");
    assert_eq!(studio.app.saved_at(ways, TO_B), Some(0.0), "the grid shows the slot that plays");
}

#[test]
fn the_slots_of_a_matrix_are_kept_with_the_project() {
    let (mut studio, ways) = a_sine_through_a_matrix();
    set(&mut studio, ways, TO_B, 25.0);
    studio.run(Action::SaveSlot { module: ways, slot: 1 });
    let path = studio.folder.join("slots.noot");
    studio.run(Action::SaveAs(path.clone()));
    studio.app.wait();

    let mut again = Studio::new();
    again.run(Action::Open(path));
    again.app.wait();
    let ways = again.app.doc().modules.iter().find(|module| module.kind == "noot.matrix").unwrap().id;
    assert_eq!(saved(&again, ways, 1), Some([100.0, 25.0]));
    assert_eq!(setting(&again, ways, matrix::SLOT), 2.0);
}
