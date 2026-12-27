//! Letters: a letter of the project moves settings of modules from the cells of its column
//! in a pattern.
// Tests are not real-time code.
#![allow(clippy::disallowed_macros, clippy::disallowed_methods)]

mod common;

use common::*;
use noot_core::TICKS_PER_BEAT;
use noot_doc::{Curve, How, Id, KNOB_TOP, Line, ParamColumn, ParamRef};
use noot_module_api::{Param, Str, table};

// In a debug build, any allocation inside `assert_no_alloc` aborts the test run.
#[cfg(debug_assertions)]
#[global_allocator]
static ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// The only parameter of `Steady` (its level, from -1 to 1) and of `Gain` (from 0 to 2).
const PARAM: usize = 0;

/// A steady level that is heard, with its knob at a half, and the letter A that moves the
/// level across the whole travel of the knob. Returns (rig, the steady level).
fn a_letter_for_the_level() -> (Rig, Id) {
    let mut rig = Rig::new();
    let steady = rig.add(table::<Steady>());
    rig.set(steady, PARAM, 0.5);
    rig.edit(|e| e.assign_letter('A', ParamRef { module: steady, param: PARAM }, How::FULL).unwrap());
    (rig, steady)
}

/// Gives a pattern a column of a letter, with these cells.
fn column(rig: &mut Rig, pattern: Id, letter: char, cells: &[(u32, u8)]) {
    rig.edit(|e| {
        e.add_letter_column(pattern, letter).unwrap();
        e.change_pattern(pattern, |p| drop(p.letters.insert(letter, cells.iter().copied().collect()))).unwrap();
    });
}

/// A pattern of four beats, one row to the beat, with a column of a letter.
fn with_a_column(rig: &mut Rig, owner: Id, letter: char, cells: &[(u32, u8)]) -> Id {
    let pattern = rig.pattern(owner, 4, 1, &[]);
    column(rig, pattern, letter, cells);
    pattern
}

/// The level at the start of each beat, for a number of beats.
fn beat_by_beat(rig: &mut Rig, beats: usize) -> Vec<f32> {
    rig.run(beats * BEAT).iter().step_by(BEAT).copied().collect()
}

/// The level now, to a hundredth.
fn level(rig: &mut Rig) -> f32 {
    (rig.run(1)[0] * 100.0).round() / 100.0
}

// ---- What a cell does

#[test]
fn a_cell_of_a_letter_column_moves_the_setting_of_the_letter_and_it_stays_there() {
    let (mut rig, steady) = a_letter_for_the_level();
    with_a_column(&mut rig, steady, 'A', &[(1, KNOB_TOP), (2, 0)]);
    rig.play();
    // The second time round nothing is on the first row, so the level stays.
    assert_eq!(beat_by_beat(&mut rig, 6), [0.5, 1.0, -1.0, -1.0, -1.0, 1.0]);
}

#[test]
fn a_letter_moves_every_setting_in_its_list() {
    let mut rig = Rig::new();
    let steady = rig.add_alone(table::<Steady>());
    let gain = rig.add(table::<Gain>());
    rig.link(steady, gain);
    rig.edit(|e| {
        e.assign_letter('A', ParamRef { module: steady, param: PARAM }, How::FULL).unwrap();
        e.assign_letter('A', ParamRef { module: gain, param: PARAM }, How::FULL).unwrap();
    });
    with_a_column(&mut rig, gain, 'A', &[(1, KNOB_TOP)]);
    rig.play();
    rig.run(BEAT);
    assert_eq!(level(&mut rig), 2.0, "the level is at 1 and the gain at 2");
}

#[test]
fn a_letter_with_no_setting_moves_nothing_and_a_pattern_can_still_have_its_column() {
    let mut rig = Rig::new();
    let steady = rig.add(table::<Steady>());
    rig.set(steady, PARAM, 0.5);
    with_a_column(&mut rig, steady, 'Q', &[(0, KNOB_TOP)]);
    rig.play();
    assert_eq!(beat_by_beat(&mut rig, 2), [0.5, 0.5]);
}

/// The level that a cell gives, to a hundredth, when the letter moves it in this way.
fn level_at(how: How, cell: u8) -> f32 {
    let (mut rig, steady) = a_letter_for_the_level();
    rig.edit(|e| e.assign_letter('A', ParamRef { module: steady, param: PARAM }, how).unwrap());
    with_a_column(&mut rig, steady, 'A', &[(0, cell)]);
    rig.play();
    rig.run(64);
    level(&mut rig)
}

#[test]
fn min_and_max_are_where_the_knob_is_at_00_and_at_ff() {
    // The knob of the level is in the middle at 0 and at its top at 1.
    let upper_half = |curve, inverse| How::Range { min: 0.5, max: 1.0, curve, inverse };
    let linear = upper_half(Curve::Linear, false);
    assert_eq!(level_at(linear.clone(), 0x00), 0.0);
    assert_eq!(level_at(linear.clone(), 0x80), 0.5);
    assert_eq!(level_at(linear, 0xFF), 1.0);
}

#[test]
fn with_inverse_a_cell_does_what_its_mirror_does() {
    let inverse = How::Range { min: 0.5, max: 1.0, curve: Curve::Linear, inverse: true };
    assert_eq!(level_at(inverse.clone(), 0x00), 1.0);
    assert_eq!(level_at(inverse.clone(), 0x7F), 0.5);
    assert_eq!(level_at(inverse, 0xFF), 0.0);
}

#[test]
fn the_curve_bends_the_way_between_min_and_max() {
    let slow_to_start = How::Range { min: 0.5, max: 1.0, curve: Curve::Exp, inverse: false };
    assert_eq!(level_at(slow_to_start.clone(), 0x80), 0.25);
    assert_eq!(level_at(slow_to_start, 0xFF), 1.0);
}

#[test]
fn a_setting_with_positions_takes_the_position_that_holds_the_value_or_the_default() {
    const TYPES: &[Str] = &[Str::new("Room"), Str::new("Hall"), Str::new("Plate")];
    let kind = Param::switch("type", TYPES, 0);
    let how = How::Positions { values: vec![(0x00, 0x00, 0), (0x40, 0x7F, 2)], default: 1 };
    let chosen = |cell: u8| noot_engine::letter_value(&kind, &how, cell);
    assert_eq!([chosen(0x00), chosen(0x40), chosen(0x7F)], [0.0, 2.0, 2.0]);
    assert_eq!([chosen(0x01), chosen(0x80), chosen(0xFF)], [1.0; 3], "no row holds these values");
}

#[test]
fn at_first_00_is_the_first_position_of_a_switch_of_two_and_all_else_is_the_second() {
    const ON_OFF: &[Str] = &[Str::new("off"), Str::new("on")];
    let switch = Param::switch("on", ON_OFF, 0);
    let chosen = |cell: u8| noot_engine::letter_value(&switch, &How::positions(2), cell);
    assert_eq!([chosen(0x00), chosen(0x01), chosen(0xFF)], [0.0, 1.0, 1.0]);
}

#[test]
fn at_first_each_position_of_a_longer_switch_has_its_own_number_and_all_else_is_the_first() {
    const TYPES: &[Str] = &[Str::new("Room"), Str::new("Hall"), Str::new("Plate")];
    let kind = Param::switch("type", TYPES, 0);
    let chosen = |cell: u8| noot_engine::letter_value(&kind, &How::positions(3), cell);
    assert_eq!([chosen(0x00), chosen(0x01), chosen(0x02), chosen(0x03), chosen(0xFF)], [0.0, 1.0, 2.0, 0.0, 0.0]);
}

#[test]
fn a_value_that_is_typed_into_a_second_position_leaves_the_first() {
    let mut how = How::Positions { values: vec![(0x00, 0x3F, 0), (0x40, 0x7F, 1)], default: 2 };
    let taken = how.set_values(1, &[(0x30, 0x7F)]);
    assert_eq!(taken, 0x10, "0x30 to 0x3F were of the first position");
    assert_eq!(how.values_of(0), [(0x00, 0x2F)]);
    assert_eq!(how.values_of(1), [(0x30, 0x7F)]);
}

// ---- Who has a setting

#[test]
fn a_hand_on_the_knob_has_the_setting_until_the_next_cell() {
    let (mut rig, steady) = a_letter_for_the_level();
    with_a_column(&mut rig, steady, 'A', &[(1, KNOB_TOP), (3, 0)]);
    rig.play();
    rig.run(BEAT + 64);
    assert_eq!(level(&mut rig), 1.0, "where the cell put it");
    rig.set(steady, PARAM, 0.25);
    rig.settle();
    assert_eq!(level(&mut rig), 0.25, "the hand has it");
    rig.run(2 * BEAT);
    assert_eq!(level(&mut rig), -1.0, "the next cell has it again");
}

#[test]
fn of_two_letters_with_the_same_setting_the_cell_that_is_played_last_has_it() {
    let (mut rig, steady) = a_letter_for_the_level();
    rig.edit(|e| e.assign_letter('B', ParamRef { module: steady, param: PARAM }, How::FULL).unwrap());
    let pattern = with_a_column(&mut rig, steady, 'A', &[(1, KNOB_TOP)]);
    column(&mut rig, pattern, 'B', &[(2, 0)]);
    rig.play();
    assert_eq!(beat_by_beat(&mut rig, 4), [0.5, 1.0, -1.0, -1.0]);
}

#[test]
fn of_two_letters_in_the_same_row_the_one_nearer_to_a_has_the_setting() {
    let (mut rig, steady) = a_letter_for_the_level();
    rig.edit(|e| e.assign_letter('B', ParamRef { module: steady, param: PARAM }, How::FULL).unwrap());
    let pattern = with_a_column(&mut rig, steady, 'B', &[(1, 0)]);
    column(&mut rig, pattern, 'A', &[(1, KNOB_TOP)]);
    rig.play();
    assert_eq!(beat_by_beat(&mut rig, 3), [0.5, 1.0, 1.0]);
}

#[test]
fn a_line_that_is_drawn_in_a_pattern_has_its_setting_while_the_pattern_plays() {
    let (mut rig, steady) = a_letter_for_the_level();
    let pattern = with_a_column(&mut rig, steady, 'A', &[(1, 0)]);
    let level_at_the_top = Line { param: PARAM, points: vec![(0, 1.0)] };
    rig.edit(|e| e.change_pattern(pattern, |p| p.lines.push(level_at_the_top)).unwrap());
    rig.play();
    assert_eq!(beat_by_beat(&mut rig, 3), [1.0, 1.0, 1.0]);
}

/// A steady level of 1 through a gain. The gain has an automation track that keeps it at 2,
/// the top of its knob, and its own knob is at 1. The letter A moves the gain, and a pattern
/// of the gain puts it at 0 on its second row. The song is 8 beats long.
fn a_letter_and_an_automation_track_for_the_gain() -> Rig {
    let mut rig = Rig::new();
    let steady = rig.add_alone(table::<Steady>());
    let gain = rig.add(table::<Gain>());
    rig.link(steady, gain);
    rig.edit(|e| {
        e.add_automation(gain, PARAM, vec![(0, 1.0)]).unwrap();
        e.assign_letter('A', ParamRef { module: gain, param: PARAM }, How::FULL).unwrap();
    });
    let pattern = with_a_column(&mut rig, gain, 'A', &[(1, 0)]);
    rig.block(pattern, 0, 8);
    rig
}

#[test]
fn an_automation_track_has_its_setting_and_no_letter_moves_it_while_the_song_plays() {
    let mut rig = a_letter_and_an_automation_track_for_the_gain();
    rig.play_song();
    assert_eq!(beat_by_beat(&mut rig, 4), [2.0, 2.0, 2.0, 2.0]);
}

#[test]
fn an_automation_track_does_nothing_in_pattern_mode_so_the_letter_moves_its_setting() {
    let mut rig = a_letter_and_an_automation_track_for_the_gain();
    rig.play();
    assert_eq!(beat_by_beat(&mut rig, 4), [1.0, 0.0, 0.0, 0.0]);
}

#[test]
fn a_parameter_column_of_an_older_project_still_plays_beside_the_letters() {
    let (mut rig, steady) = a_letter_for_the_level();
    let pattern = with_a_column(&mut rig, steady, 'A', &[(2, 0)]);
    let column = ParamColumn { module: steady, param: PARAM, cells: [(1, KNOB_TOP)].into() };
    rig.edit(|e| e.change_pattern(pattern, |p| p.columns.push(column)).unwrap());
    rig.play();
    assert_eq!(beat_by_beat(&mut rig, 3), [0.5, 1.0, -1.0]);
}

// ---- Who has a letter

/// A steady level that is heard, with the letter A for its level, and two other modules
/// that each have a pattern with a column of A. The pattern of the first puts the level at
/// the top on its first row. That of the second puts it at the bottom on its second row.
/// The first is higher in the order of A. Returns (rig, [first, second], their patterns).
fn two_owners_of_a_letter() -> (Rig, [Id; 2], [Id; 2]) {
    let (mut rig, _) = a_letter_for_the_level();
    let owners = [rig.add_alone(table::<Clicks>()), rig.add_alone(table::<Clicks>())];
    let first = with_a_column(&mut rig, owners[0], 'A', &[(0, KNOB_TOP)]);
    let second = with_a_column(&mut rig, owners[1], 'A', &[(1, 0)]);
    (rig, owners, [first, second])
}

#[test]
fn an_owner_comes_into_the_order_of_a_letter_at_its_end_with_its_first_column() {
    let (rig, owners, _) = two_owners_of_a_letter();
    assert_eq!(rig.doc.owners_of('A'), owners);
    assert_eq!(rig.doc.letters[&'A'].order, owners);
}

#[test]
fn while_two_patterns_play_only_the_cells_of_the_higher_owner_count() {
    let (mut rig, _, [first, second]) = two_owners_of_a_letter();
    rig.block(first, 0, 4);
    rig.block(second, 0, 8);
    rig.play_song();
    // The pattern of the first ends at beat 4. From its next cell on, the second has A.
    assert_eq!(beat_by_beat(&mut rig, 7), [1.0, 1.0, 1.0, 1.0, 1.0, -1.0, -1.0]);
}

#[test]
fn the_order_of_a_letter_can_be_turned_round() {
    let (mut rig, [one, two], [first, second]) = two_owners_of_a_letter();
    rig.edit(|e| e.set_letter_order('A', vec![two, one]).unwrap());
    rig.block(first, 0, 4);
    rig.block(second, 0, 8);
    rig.play_song();
    assert_eq!(beat_by_beat(&mut rig, 3), [0.5, -1.0, -1.0]);
}

#[test]
fn the_order_of_owners_also_works_while_the_patterns_play_by_themselves() {
    let (mut rig, ..) = two_owners_of_a_letter();
    rig.play();
    assert_eq!(beat_by_beat(&mut rig, 3), [1.0, 1.0, 1.0]);
}

#[test]
fn the_engine_says_who_has_a_letter_and_what_its_last_value_is() {
    let (mut rig, [one, two], [first, second]) = two_owners_of_a_letter();
    rig.block(first, 0, 4);
    rig.block(second, 0, 8);
    assert_eq!((rig.controller.letter_owner(0), rig.controller.letter_value(0)), (None, None));
    rig.play_song();
    rig.run(BEAT);
    assert_eq!((rig.controller.letter_owner(0), rig.controller.letter_value(0)), (Some(one), Some(KNOB_TOP)));
    rig.run(5 * BEAT);
    assert_eq!((rig.controller.letter_owner(0), rig.controller.letter_value(0)), (Some(two), Some(0)));
    assert_eq!(rig.controller.letter_owner(1), None, "no pattern has a column of B");
}

// ---- Start, jump and stop

#[test]
fn when_play_starts_a_setting_that_a_letter_moved_goes_back_to_its_knob() {
    let (mut rig, steady) = a_letter_for_the_level();
    with_a_column(&mut rig, steady, 'A', &[(1, KNOB_TOP)]);
    rig.play();
    rig.run(2 * BEAT);
    rig.controller.stop();
    assert_eq!(level(&mut rig), 1.0, "nothing changes at stop");
    rig.controller.play(0);
    assert_eq!(beat_by_beat(&mut rig, 2), [0.5, 1.0], "the same as the first time");
}

#[test]
fn when_play_starts_in_the_middle_each_column_gives_its_last_value_above_that_place() {
    let (mut rig, steady) = a_letter_for_the_level();
    with_a_column(&mut rig, steady, 'A', &[(0, KNOB_TOP), (1, 0x40), (3, 0)]);
    rig.settle();
    rig.controller.play(2 * TICKS_PER_BEAT);
    rig.run(64);
    assert_eq!(level(&mut rig), -0.5, "the cell 40 of the second row");
}

#[test]
fn a_block_that_begins_inside_its_pattern_first_gives_the_last_value_above_that_place() {
    let (mut rig, steady) = a_letter_for_the_level();
    let pattern = with_a_column(&mut rig, steady, 'A', &[(1, KNOB_TOP)]);
    let block = rig.block(pattern, 2, 2);
    rig.edit(|e| e.change_block(block, |block| block.offset = 2 * TICKS_PER_BEAT).unwrap());
    rig.play_song();
    assert_eq!(beat_by_beat(&mut rig, 4), [0.5, 0.5, 1.0, 1.0]);
}

#[test]
fn when_the_song_goes_back_to_the_start_of_its_loop_the_settings_go_back_to_their_knobs() {
    let (mut rig, steady) = a_letter_for_the_level();
    let pattern = with_a_column(&mut rig, steady, 'A', &[(1, KNOB_TOP)]);
    rig.block(pattern, 0, 4);
    rig.edit(|e| e.set_loop(Some((0, 2 * TICKS_PER_BEAT))).unwrap());
    rig.play_song();
    assert_eq!(beat_by_beat(&mut rig, 4), [0.5, 1.0, 0.5, 1.0]);
}

#[test]
fn a_letter_can_be_given_a_value_by_hand() {
    let (mut rig, _) = a_letter_for_the_level();
    rig.settle();
    rig.controller.set_letter(0, KNOB_TOP);
    rig.run(64);
    assert_eq!(level(&mut rig), 1.0);
    assert_eq!(rig.controller.letter_value(0), Some(KNOB_TOP));
}
