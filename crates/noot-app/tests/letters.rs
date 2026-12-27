//! Letters: a letter of the project moves settings of modules from the cells of its column
//! in a pattern.

mod common;

use common::*;
use noot_app::{Action, Cursor, Grey, Selected, Tab};
use noot_doc::{Curve, How, Id, Note, ParamRef};
use noot_modules::{delay, filter, sine};

fn level(sine: Id) -> ParamRef {
    ParamRef { module: sine, param: sine::LEVEL }
}

/// A sine with a pattern of 64 rows and 4 tracks in the editor.
fn with_a_pattern() -> (Studio, Id) {
    let mut studio = Studio::new();
    let sine = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(sine));
    studio.run(Action::ShowTab(Tab::Pattern));
    (studio, sine)
}

/// As `with_a_pattern`. The letter A moves the level of the sine, and the pattern has a
/// column of A. The cursor is on the first digit of the column.
fn with_a_column() -> (Studio, Id) {
    let (mut studio, sine) = with_a_pattern();
    studio.run(Action::AssignLetter { letter: 'A', target: level(sine), alone: false });
    studio.run(Action::LetterColumn('A'));
    (studio, sine)
}

/// The first column of values comes after the four tracks.
const COLUMN: usize = 4;

fn at(row: u32, track: usize, part: usize) -> Cursor {
    Cursor { row, track, part }
}

/// What is written in the column of a letter of the pattern in the editor: (row, value).
fn cells(studio: &Studio, letter: char) -> Vec<(u32, u8)> {
    studio.app.pattern().unwrap().letters[&letter].iter().map(|(row, value)| (*row, *value)).collect()
}

/// Types into a row of the first column of values.
fn type_at(studio: &mut Studio, row: u32, typed: &str) {
    studio.run(Action::SetCursor { cursor: at(row, COLUMN, 1), select: false });
    typed.chars().for_each(|c| studio.run(Action::Type(c)));
}

fn select(studio: &mut Studio, rows: std::ops::RangeInclusive<u32>, tracks: std::ops::RangeInclusive<usize>) {
    studio.run(Action::SetCursor { cursor: at(*rows.start(), *tracks.start(), 1), select: false });
    studio.run(Action::SetCursor { cursor: at(*rows.end(), *tracks.end(), 1), select: true });
}

/// The settings that a letter moves.
fn moves(studio: &Studio, letter: char) -> Vec<ParamRef> {
    let letter = studio.app.doc().letters.get(&letter);
    letter.map_or(Vec::new(), |letter| letter.moves.iter().map(|assignment| assignment.target).collect())
}

fn how(studio: &Studio, letter: char, target: ParamRef) -> How {
    let letter = &studio.app.doc().letters[&letter];
    letter.moves.iter().find(|assignment| assignment.target == target).unwrap().how.clone()
}

// ---- A letter and its settings

#[test]
fn a_click_on_a_letter_in_the_menu_of_a_knob_gives_the_setting_to_the_letter_with_the_full_range() {
    let (mut studio, sine) = with_a_pattern();
    studio.run(Action::AssignLetter { letter: 'A', target: level(sine), alone: false });
    assert_eq!(moves(&studio, 'A'), [level(sine)]);
    assert_eq!(how(&studio, 'A', level(sine)), How::FULL);
    assert_eq!(studio.app.status, "Sine level is in the letter A. No pattern has a column of it yet");
    assert_eq!(studio.app.undo_label(), Some("Give Sine level to the letter A"));
    assert_eq!(studio.app.letters_of(sine, sine::LEVEL), ['A'], "the knob shows the letter");
    assert_eq!(studio.app.moved_by(sine, sine::LEVEL).as_deref(), Some("Moved by the letter A"));

    // A letter moves as many settings as it is given.
    let attack = ParamRef { module: sine, param: sine::ATTACK };
    studio.run(Action::AssignLetter { letter: 'A', target: attack, alone: false });
    assert_eq!(moves(&studio, 'A'), [level(sine), attack]);
    assert_eq!(studio.app.letter_head('A'), "level +1", "with no name: its first setting, and how many more");
}

#[test]
fn a_second_click_takes_the_setting_out_of_the_letter() {
    let (mut studio, sine) = with_a_pattern();
    studio.run(Action::AssignLetter { letter: 'A', target: level(sine), alone: false });
    studio.run(Action::AssignLetter { letter: 'A', target: level(sine), alone: false });
    assert!(studio.app.doc().letters.is_empty(), "a letter with nothing is a free letter");
    assert_eq!(studio.app.status, "Sine level is out of the letter A");
}

#[test]
fn a_click_with_shift_clears_the_letter_first_and_it_then_moves_only_this_setting() {
    let (mut studio, sine) = with_a_column();
    let attack = ParamRef { module: sine, param: sine::ATTACK };
    studio.run(Action::AssignLetter { letter: 'A', target: attack, alone: false });
    studio.run(Action::NameLetter { letter: 'A', name: "Sweep".into() });
    type_at(&mut studio, 0, "80");

    let release = ParamRef { module: sine, param: sine::RELEASE };
    studio.run(Action::AssignLetter { letter: 'A', target: release, alone: true });
    assert_eq!(moves(&studio, 'A'), [release]);
    assert_eq!(studio.app.doc().letters[&'A'].name, "", "the name went with the settings");
    assert_eq!(cells(&studio, 'A'), [(0, 0x80)], "the column and its cells stay, and now move the release");
    assert_eq!(
        studio.app.status,
        "The letter A was cleared: 2 settings went. It moves only Sine release. 1 pattern has a column of it"
    );

    // It is one step to undo.
    assert_eq!(studio.app.undo_label(), Some("Give the letter A only Sine release"));
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(moves(&studio, 'A'), [level(sine), attack]);
    assert_eq!(studio.app.doc().letters[&'A'].name, "Sweep");
}

#[test]
fn a_click_with_shift_on_a_letter_that_has_this_setting_gives_it_the_full_range_again() {
    let (mut studio, sine) = with_a_pattern();
    studio.run(Action::AssignLetter { letter: 'A', target: level(sine), alone: false });
    let narrow = How::Range { min: 0.2, max: 0.4, curve: Curve::Exp, inverse: true };
    studio.run(Action::SetAssignment { letter: 'A', target: level(sine), how: narrow, done: true });
    studio.run(Action::AssignLetter { letter: 'A', target: level(sine), alone: true });
    assert_eq!(how(&studio, 'A', level(sine)), How::FULL);
    assert_eq!(studio.app.status, "Sine level is the only setting of the letter A. No pattern has a column of it yet");
}

#[test]
fn a_setting_with_positions_gets_a_table_and_the_values_of_a_position_are_typed() {
    let (mut studio, _) = with_a_pattern();
    let filter = studio.add("noot.filter");
    let kind = ParamRef { module: filter, param: filter::KIND };
    studio.run(Action::AssignLetter { letter: 'B', target: kind, alone: false });
    // Low pass, band pass, high pass: 00, 01 and 02 choose one each, and the first is the default.
    assert_eq!(how(&studio, 'B', kind), How::positions(3));

    studio.run(Action::SetPositionValues { letter: 'B', target: kind, position: 2, text: "02, 80-FF".into() });
    assert_eq!(how(&studio, 'B', kind).values_of(2), [(0x02, 0x02), (0x80, 0xFF)]);
    assert_eq!(
        studio.app.assignment_value(&studio.app.doc().letters[&'B'].moves[0], 0x90).as_deref(),
        Some("high pass")
    );
    assert_eq!(
        studio.app.assignment_value(&studio.app.doc().letters[&'B'].moves[0], 0x40).as_deref(),
        Some("low pass")
    );

    // A value chooses one position: it leaves the position that had it.
    studio.run(Action::SetPositionValues { letter: 'B', target: kind, position: 1, text: "01 02".into() });
    assert_eq!(how(&studio, 'B', kind).values_of(2), [(0x80, 0xFF)]);
    assert_eq!(studio.app.status, "1 value left the position that had them: a value chooses one position");

    studio.run(Action::SetPositionValues { letter: 'B', target: kind, position: 1, text: "1G".into() });
    assert_eq!(studio.app.status, "\"1G\" is not a value from 00 to FF");
    assert_eq!(how(&studio, 'B', kind).values_of(1), [(0x01, 0x02)], "nothing was changed");
}

#[test]
fn a_setting_that_is_held_in_beats_joins_no_letter() {
    let (mut studio, _) = with_a_pattern();
    let delay = studio.add("noot.delay");
    studio.run(Action::HoldInBeats { module: delay, param: delay::TIME, on: true });
    studio.run(Action::AssignLetter {
        letter: 'A',
        target: ParamRef { module: delay, param: delay::TIME },
        alone: false,
    });
    assert!(studio.app.doc().letters.is_empty());
    assert_eq!(studio.app.status, "Delay time is held in beats, and no letter moves it");
}

#[test]
fn a_letter_is_named_and_cleared() {
    let (mut studio, sine) = with_a_column();
    studio.run(Action::NameLetter { letter: 'A', name: " Sweep ".into() });
    assert_eq!(studio.app.letter_head('A'), "Sweep", "the name stands in the heading of its columns");

    studio.run(Action::ClearLetter('A'));
    assert!(moves(&studio, 'A').is_empty());
    assert_eq!(studio.app.letter_head('A'), "");
    assert_eq!(studio.app.status, "The letter A is cleared. Its column stays in 1 pattern, and moves nothing");
    assert!(studio.app.pattern().unwrap().letters.contains_key(&'A'));
    assert_eq!(studio.app.doc().owners_of('A'), [sine], "the order of its owners stays too");
}

#[test]
fn deleting_a_module_takes_its_settings_out_of_the_letters_and_undo_brings_them_back() {
    let (mut studio, sine) = with_a_column();
    let filter = studio.add("noot.filter");
    let cutoff = ParamRef { module: filter, param: filter::CUTOFF };
    studio.run(Action::AssignLetter { letter: 'A', target: cutoff, alone: false });
    studio.run(Action::Select(Selected::Module(filter)));
    studio.run(Action::DeleteSelected);
    assert_eq!(moves(&studio, 'A'), [level(sine)]);
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(moves(&studio, 'A'), [level(sine), cutoff]);
}

#[test]
fn the_slider_try_moves_the_settings_of_a_letter_by_hand_and_changes_nothing_in_the_project() {
    let (mut studio, sine) = with_a_column();
    let before = studio.app.undo_label().map(String::from);
    studio.settle();
    studio.run(Action::TryLetter { letter: 'A', value: 0xFF });
    studio.settle();
    assert_eq!(studio.app.moved(sine, sine::LEVEL), Some(1.0));
    assert_eq!(studio.app.status, "A at FF: Sine level 100 %");
    assert_eq!(studio.app.doc().module(sine).unwrap().params[sine::LEVEL], 0.5, "the knob is not turned");
    assert_eq!(studio.app.undo_label().map(String::from), before, "there is nothing to undo");

    studio.run(Action::TryLetter { letter: 'C', value: 0x10 });
    assert_eq!(studio.app.status, "C moves nothing yet");
}

// ---- How a letter moves a setting

#[test]
fn a_cell_puts_the_setting_between_the_min_and_the_max_of_its_range() {
    let (mut studio, sine) = with_a_column();
    let narrow = How::Range { min: 0.2, max: 0.6, curve: Curve::Linear, inverse: false };
    studio.run(Action::SetAssignment { letter: 'A', target: level(sine), how: narrow, done: true });
    assert_eq!(studio.app.undo_label(), Some("Change how A moves Sine level"));
    type_at(&mut studio, 0, "FF");
    assert_eq!(studio.app.status, "A is FF: Sine level 60 %");
    type_at(&mut studio, 4, "00");
    studio.settle();

    studio.keys(&["Space"]);
    studio.sound(2 * ROW);
    assert!((studio.app.moved(sine, sine::LEVEL).unwrap() - 0.6).abs() < 1e-4, "FF is the max");
    studio.sound(4 * ROW);
    assert!((studio.app.moved(sine, sine::LEVEL).unwrap() - 0.2).abs() < 1e-4, "00 is the min");
}

#[test]
fn with_inverse_on_00_gives_the_max() {
    let (mut studio, sine) = with_a_column();
    let inverse = How::Range { min: 0.0, max: 1.0, curve: Curve::Linear, inverse: true };
    studio.run(Action::SetAssignment { letter: 'A', target: level(sine), how: inverse, done: true });
    type_at(&mut studio, 0, "00");
    assert_eq!(studio.app.status, "A is 00: Sine level 100 %");
}

// ---- Letter columns

#[test]
fn a_click_on_a_letter_in_the_panel_gives_the_pattern_a_column_and_the_cursor_goes_into_it() {
    let (mut studio, sine) = with_a_pattern();
    studio.run(Action::AssignLetter { letter: 'A', target: level(sine), alone: false });
    studio.run(Action::SetCursor { cursor: at(3, 0, 0), select: false });
    studio.run(Action::LetterColumn('A'));
    assert_eq!(cells(&studio, 'A'), []);
    assert_eq!(studio.app.view.cursor, at(3, COLUMN, 1), "the first digit of the new column, in the same row");
    assert_eq!(studio.app.letter_at_cursor(), Some('A'));
    assert_eq!(studio.app.status, "A column of A (level): type values from 00 to FF");
    assert_eq!(studio.app.undo_label(), Some("Add a column of A"));
    assert_eq!(studio.app.doc().owners_of('A'), [sine], "its owner comes into the order of the letter");
}

#[test]
fn a_column_of_a_letter_that_moves_nothing_can_be_added_and_the_status_line_says_what_to_do() {
    let (mut studio, _) = with_a_pattern();
    studio.run(Action::LetterColumn('Q'));
    assert_eq!(studio.app.status, "Q moves nothing yet: give it a setting from the menu of a knob");
    assert_eq!(studio.app.letter_column(studio.app.pattern().unwrap(), 'Q').grey, Some(Grey::Nothing));
    studio.run(Action::Type('4'));
    studio.run(Action::Type('0'));
    assert_eq!(studio.app.status, "Q is 40. It moves nothing yet");
    assert_eq!(cells(&studio, 'Q'), [(0, 0x40)], "the cell is kept for when the letter has a setting");
}

#[test]
fn the_columns_stand_in_the_order_of_the_alphabet() {
    let (mut studio, _) = with_a_pattern();
    studio.run(Action::LetterColumn('C'));
    assert_eq!(studio.app.view.cursor.track, COLUMN);
    studio.run(Action::LetterColumn('A'));
    assert_eq!(studio.app.view.cursor.track, COLUMN, "A comes before C");
    assert_eq!(studio.app.letter_at_cursor(), Some('A'));
    studio.keys(&["Tab"]);
    assert_eq!(studio.app.letter_at_cursor(), Some('C'));
}

#[test]
fn a_second_click_takes_the_column_away_with_its_cells_and_undo_brings_them_back() {
    let (mut studio, _) = with_a_column();
    type_at(&mut studio, 0, "42");
    type_at(&mut studio, 1, "43");
    studio.run(Action::LetterColumn('A'));
    assert!(studio.app.pattern().unwrap().letters.is_empty());
    assert_eq!(studio.app.status, "The column of A is taken away with its 2 cells. Undo brings them back");
    assert_eq!(studio.app.view.cursor.track, 3, "the cursor is back in the last track");
    assert!(studio.app.doc().owners_of('A').is_empty(), "its owner left the order of the letter");

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(cells(&studio, 'A'), [(0, 0x42), (1, 0x43)]);
}

#[test]
fn two_digits_typed_into_a_letter_column_are_a_value_and_the_status_line_says_what_it_does() {
    let (mut studio, _) = with_a_column();
    studio.run(Action::Type('8'));
    assert_eq!(cells(&studio, 'A'), [(0, 0x80)], "the first digit is the sixteens");
    assert_eq!(studio.app.view.cursor, at(0, COLUMN, 2), "on to the second digit");

    studio.run(Action::Type('c'));
    assert_eq!(cells(&studio, 'A'), [(0, 0x8C)]);
    assert_eq!(studio.app.status, "A is 8C: Sine level 55 %", "said in the unit of the setting");
    assert_eq!(studio.app.view.cursor, at(1, COLUMN, 1), "down by the edit step, and back to the first digit");
    assert_eq!(studio.app.undo_label(), Some("Enter the letter A"));

    studio.run(Action::Type('z'));
    assert_eq!(cells(&studio, 'A'), [(0, 0x8C)], "not a digit");
    assert_eq!(studio.app.status, "A letter column takes two digits, from 00 to FF");
}

#[test]
fn a_cell_moves_the_setting_from_its_row_on_and_the_knob_in_the_project_is_not_turned() {
    let (mut studio, sine) = with_a_column();
    type_at(&mut studio, 0, "FF");
    type_at(&mut studio, 8, "40");
    studio.settle();
    assert_eq!(studio.app.moved(sine, sine::LEVEL), None, "nothing has played yet");

    studio.keys(&["Space"]);
    studio.sound(4 * ROW);
    assert_eq!(studio.app.moved(sine, sine::LEVEL), Some(1.0), "FF on row 0 is the top of the range");
    assert_eq!(studio.app.letter_now('A'), Some(0xFF));
    studio.sound(8 * ROW);
    let now = studio.app.moved(sine, sine::LEVEL).unwrap();
    assert!((now - 64.0 / 255.0).abs() < 1e-4, "40 on row 8 is a quarter of the way up: {now}");
    assert_eq!(studio.app.doc().module(sine).unwrap().params[sine::LEVEL], 0.5);
}

#[test]
fn a_letter_moves_a_setting_of_any_module_from_a_pattern_of_another() {
    let (mut studio, _) = with_a_pattern();
    let filter = studio.add("noot.filter");
    let resonance = ParamRef { module: filter, param: filter::RESONANCE };
    studio.run(Action::AssignLetter { letter: 'A', target: resonance, alone: false });
    studio.run(Action::LetterColumn('A'));
    type_at(&mut studio, 0, "FF");
    studio.settle();

    studio.keys(&["Space"]);
    studio.sound(2 * ROW);
    assert_eq!(studio.app.moved(filter, filter::RESONANCE), Some(1.0));
}

#[test]
fn the_cursor_walks_on_from_the_last_track_through_the_digits_of_the_letter_columns() {
    let (mut studio, _) = with_a_column();
    studio.run(Action::LetterColumn('B'));
    studio.run(Action::SetCursor { cursor: at(2, 3, 5), select: false });
    studio.keys(&["Right"]);
    assert_eq!(studio.app.view.cursor, at(2, COLUMN, 1), "from the end of the last track into the first column");
    studio.keys(&["Right", "Right"]);
    assert_eq!(studio.app.view.cursor, at(2, COLUMN + 1, 1), "a column has two places");
    studio.keys(&["Right", "Right"]);
    assert_eq!(studio.app.view.cursor, at(2, COLUMN + 1, 2), "and the last column is where it stops");

    studio.keys(&["Shift+Tab"]);
    assert_eq!(studio.app.view.cursor, at(2, COLUMN, 1));
    studio.keys(&["Left"]);
    assert_eq!(studio.app.view.cursor, at(2, 3, 5), "back into the last track");
    studio.keys(&["Tab", "Down"]);
    assert_eq!(studio.app.view.cursor, at(3, COLUMN, 1), "Tab goes from track to column as from track to track");
}

#[test]
fn a_full_stop_empties_the_cell_of_a_letter_column_under_the_cursor() {
    let (mut studio, _) = with_a_column();
    type_at(&mut studio, 0, "10");
    type_at(&mut studio, 1, "20");
    studio.run(Action::SetCursor { cursor: at(0, COLUMN, 2), select: false });
    studio.keys(&["."]);
    assert_eq!(cells(&studio, 'A'), [(1, 0x20)]);
    assert_eq!(studio.app.view.cursor.row, 1, "down by the edit step");

    studio.keys(&["Ctrl+Z"]);
    assert_eq!(cells(&studio, 'A'), [(0, 0x10), (1, 0x20)]);
}

#[test]
fn the_cells_of_a_letter_column_are_cut_copied_and_pasted_as_the_cells_of_a_track_are() {
    let (mut studio, _) = with_a_column();
    type_at(&mut studio, 0, "10");
    type_at(&mut studio, 2, "30");
    type_at(&mut studio, 9, "99");
    select(&mut studio, 0..=2, COLUMN..=COLUMN);
    studio.keys(&["Ctrl+C"]);
    studio.run(Action::SetCursor { cursor: at(8, COLUMN, 1), select: false });
    studio.keys(&["Ctrl+V"]);
    assert_eq!(cells(&studio, 'A'), [(0, 0x10), (2, 0x30), (8, 0x10), (10, 0x30)], "the empty row 9 was pasted too");

    studio.keys(&["Ctrl+Z", "Ctrl+M"]);
    assert_eq!(cells(&studio, 'A'), [(0, 0x10), (2, 0x30), (8, 0x10), (9, 0x99), (10, 0x30)], "paste mix keeps row 9");

    select(&mut studio, 0..=8, COLUMN..=COLUMN);
    studio.keys(&["Ctrl+X"]);
    assert_eq!(cells(&studio, 'A'), [(9, 0x99), (10, 0x30)]);
}

#[test]
fn a_block_that_reaches_from_the_tracks_into_the_columns_is_copied_whole() {
    let (mut studio, _) = with_a_column();
    studio.run(Action::SetCursor { cursor: at(0, 3, 0), select: false });
    studio.run(Action::EnterNote(0));
    type_at(&mut studio, 0, "7F");
    select(&mut studio, 0..=0, 3..=COLUMN);
    studio.keys(&["Ctrl+C"]);
    studio.run(Action::SetCursor { cursor: at(16, 3, 0), select: false });
    studio.keys(&["Ctrl+V"]);
    assert_eq!(studio.cell(3, 16).note, Note::On(60));
    assert_eq!(cells(&studio, 'A'), [(0, 0x7F), (16, 0x7F)]);

    studio.keys(&["Ctrl+A", "Delete"]);
    assert_eq!((studio.cell(3, 0).note, cells(&studio, 'A')), (Note::None, vec![]), "select all reaches the columns");
}

#[test]
fn notes_are_not_pasted_into_a_letter_column_and_the_user_is_told() {
    let (mut studio, _) = with_a_column();
    studio.run(Action::SetCursor { cursor: at(0, 0, 0), select: false });
    studio.run(Action::EnterNote(0));
    studio.run(Action::SetCursor { cursor: at(0, 0, 0), select: false });
    studio.keys(&["Ctrl+C"]);
    studio.run(Action::SetCursor { cursor: at(4, COLUMN, 1), select: false });
    studio.keys(&["Ctrl+V"]);
    assert_eq!(cells(&studio, 'A'), []);
    assert_eq!(
        studio.app.status,
        "1 of what was copied was left out: notes go into tracks, values into letter columns"
    );
}

#[test]
fn the_values_between_the_first_and_the_last_selected_row_of_a_letter_column_are_filled_in() {
    let (mut studio, _) = with_a_column();
    type_at(&mut studio, 0, "00");
    type_at(&mut studio, 4, "80");
    select(&mut studio, 0..=4, COLUMN..=COLUMN);
    studio.keys(&["Ctrl+I"]);
    assert_eq!(cells(&studio, 'A'), [(0, 0x00), (1, 0x20), (2, 0x40), (3, 0x60), (4, 0x80)], "a sweep");
    assert_eq!(studio.app.status, "A filled from 00 to 80 over 5 rows");
    assert_eq!(studio.app.undo_label(), Some("Fill values"));

    select(&mut studio, 8..=12, COLUMN..=COLUMN);
    studio.keys(&["Ctrl+I"]);
    assert_eq!(
        studio.app.status,
        "To fill the rows between, put a value on the first and the last row of the selection"
    );
}

#[test]
fn a_cell_that_has_a_value_is_dragged_up_and_down_as_a_volume_is() {
    let (mut studio, _) = with_a_column();
    type_at(&mut studio, 2, "40");
    studio.run(Action::TurnCell { cursor: at(2, COLUMN, 1), value: 0x50, done: false });
    studio.run(Action::TurnCell { cursor: at(2, COLUMN, 1), value: 0x60, done: true });
    assert_eq!(cells(&studio, 'A'), [(2, 0x60)]);
    assert_eq!(studio.app.status, "A is 60: Sine level 38 %");
    studio.keys(&["Ctrl+Z"]);
    assert_eq!(cells(&studio, 'A'), [(2, 0x40)], "the whole drag is one step");

    // An empty cell is not dragged.
    studio.run(Action::TurnCell { cursor: at(5, COLUMN, 1), value: 0x60, done: true });
    assert_eq!(cells(&studio, 'A'), [(2, 0x40)]);
}

#[test]
fn a_row_is_put_into_a_letter_column_and_taken_out_of_it() {
    let (mut studio, _) = with_a_column();
    type_at(&mut studio, 0, "10");
    type_at(&mut studio, 1, "20");
    type_at(&mut studio, 63, "FF");
    studio.run(Action::SetCursor { cursor: at(1, COLUMN, 1), select: false });
    studio.run(Action::InsertRow);
    assert_eq!(cells(&studio, 'A'), [(0, 0x10), (2, 0x20)], "the cell of the last row is pushed out of the pattern");
    studio.run(Action::SetCursor { cursor: at(0, COLUMN, 1), select: false });
    studio.run(Action::RemoveRow);
    assert_eq!(cells(&studio, 'A'), [(1, 0x20)]);
}

#[test]
fn stretch_and_squash_move_the_cells_of_a_letter_column_and_the_commands_for_notes_leave_them() {
    let (mut studio, _) = with_a_column();
    type_at(&mut studio, 0, "10");
    type_at(&mut studio, 1, "20");
    select(&mut studio, 0..=1, COLUMN..=COLUMN);
    studio.run(Action::Stretch);
    assert_eq!(cells(&studio, 'A'), [(0, 0x10), (2, 0x20)]);
    studio.run(Action::Squash);
    assert_eq!(cells(&studio, 'A'), [(0, 0x10), (1, 0x20)]);

    select(&mut studio, 0..=1, COLUMN..=COLUMN);
    let before = studio.app.undo_label().map(String::from);
    studio.run(Action::Transpose(1));
    studio.run(Action::Humanise);
    assert_eq!(cells(&studio, 'A'), [(0, 0x10), (1, 0x20)]);
    assert_eq!(studio.app.undo_label().map(String::from), before, "nothing was done to undo");
}

#[test]
fn with_more_or_fewer_tracks_the_cursor_stays_in_its_letter_column() {
    let (mut studio, _) = with_a_column();
    studio.run(Action::SetTracks(6));
    assert_eq!(studio.app.view.cursor, at(0, 6, 1));
    studio.run(Action::SetTracks(2));
    assert_eq!(studio.app.view.cursor, at(0, 2, 1));
    studio.run(Action::Type('F'));
    assert_eq!(cells(&studio, 'A'), [(0, 0xF0)]);
}

#[test]
fn a_variation_has_the_letter_columns_and_the_cells_of_its_original() {
    let (mut studio, _) = with_a_column();
    type_at(&mut studio, 0, "10");
    let original = studio.app.pattern().unwrap().id;
    studio.run(Action::AddVariationHere);
    assert_ne!(studio.app.pattern().unwrap().id, original, "the variation is in the editor");
    assert_eq!(cells(&studio, 'A'), [(0, 0x10)]);

    // A cell that is typed in the variation is a cell of the original too.
    type_at(&mut studio, 4, "44");
    let original = studio.app.doc().pattern(original).unwrap().clone();
    assert_eq!(original.letters[&'A'].get(&4), Some(&0x44));
}

#[test]
fn the_pattern_of_a_modulator_that_is_drawn_as_lines_has_no_letter_columns() {
    let mut studio = Studio::new();
    let lfo = studio.add("noot.lfo");
    studio.run(Action::AddPattern(lfo));
    studio.run(Action::ShowTab(Tab::Pattern));
    studio.run(Action::LetterColumn('A'));
    assert!(studio.app.pattern().unwrap().letters.is_empty());
    assert_eq!(studio.app.status, "The pattern of a modulator has lines to draw, and no letter columns");
}

// ---- Who has a letter, and when its cells do nothing

/// Two sines, each with a pattern that has a column of A. The pattern of the second is in
/// the editor. The first sine came into the order of A first.
fn two_owners() -> (Studio, Id, Id) {
    let (mut studio, first) = with_a_column();
    type_at(&mut studio, 0, "20");
    let second = studio.add_wired("noot.sine");
    studio.run(Action::AddPattern(second));
    studio.run(Action::LetterColumn('A'));
    type_at(&mut studio, 0, "E0");
    studio.settle();
    (studio, first, second)
}

#[test]
fn the_highest_owner_that_plays_has_the_letter_and_the_column_of_the_other_is_grey() {
    let (mut studio, first, second) = two_owners();
    assert_eq!(studio.app.doc().owners_of('A'), [first, second], "an owner joins the order at its end");
    let shown = studio.app.pattern().unwrap().clone();
    assert_eq!(studio.app.letter_column(&shown, 'A').grey, None, "nothing plays");

    // In pattern mode each module plays its pattern, so both columns of A play at once.
    studio.keys(&["Space"]);
    studio.sound(2 * ROW);
    assert_eq!(studio.app.letter_owner('A'), Some(first));
    assert_eq!(studio.app.letter_now('A'), Some(0x20), "the cell of the second sine did nothing");
    assert_eq!(studio.app.letter_column(&shown, 'A').grey, Some(Grey::Owner(first)));
    studio.keys(&["Space"]);

    // The order is turned round: now the second sine has the letter.
    studio.run(Action::OrderLetter { letter: 'A', owner: second, to: 0 });
    assert_eq!(studio.app.doc().owners_of('A'), [second, first]);
    assert_eq!(studio.app.undo_label(), Some("Change who has the letter A first"));
    studio.settle();
    studio.keys(&["Space"]);
    studio.sound(2 * ROW);
    assert_eq!(studio.app.letter_owner('A'), Some(second));
    assert_eq!(studio.app.letter_now('A'), Some(0xE0));
    assert_eq!(studio.app.letter_column(&shown, 'A').grey, None);
}

#[test]
fn a_column_is_grey_in_song_mode_when_the_song_has_an_automation_track_for_every_setting_of_its_letter() {
    let (mut studio, sine) = with_a_column();
    let shown = studio.app.pattern().unwrap().clone();
    studio.run(Action::AddAutomation { module: sine, param: sine::LEVEL });
    assert_eq!(studio.app.letter_column(&shown, 'A').grey, None, "in pattern mode the tracks do nothing");

    studio.run(Action::SetSongMode(true));
    let column = studio.app.letter_column(&shown, 'A');
    assert_eq!((column.grey, column.half), (Some(Grey::Song), false), "it shows before play is pressed");

    // With a second setting that has no track, the letter still moves that one.
    studio.run(Action::AssignLetter {
        letter: 'A',
        target: ParamRef { module: sine, param: sine::ATTACK },
        alone: false,
    });
    let column = studio.app.letter_column(&shown, 'A');
    assert_eq!((column.grey, column.half), (None, true));
    assert_eq!(studio.app.letter_tracks('A'), [level(sine)], "the panel says which setting the song has");
}

// ---- Recording in the song editor

#[test]
fn the_switch_knobs_to_automation_tracks_is_off_at_first_and_is_kept_with_the_project() {
    let (mut studio, _) = with_a_pattern();
    assert!(!studio.app.doc().knobs_to_tracks);
    studio.run(Action::SetKnobsToTracks(true));
    assert!(studio.app.doc().knobs_to_tracks);
    assert_eq!(studio.app.undo_label(), Some("Keep knobs as automation tracks"));
    studio.keys(&["Ctrl+Z"]);
    assert!(!studio.app.doc().knobs_to_tracks);
}

#[test]
fn with_the_switch_off_a_knob_that_is_turned_while_the_song_records_is_not_kept() {
    let (mut studio, sine) = with_a_pattern();
    studio.run(Action::ShowTab(Tab::Song));
    studio.settle();
    studio.run(Action::Record);
    assert_eq!(
        studio.app.status,
        "Recording into the song: the notes you play and the moves of controllers. Record again, or stop, ends it"
    );
    studio.sound(BEAT);
    studio.run(Action::SetParam { module: sine, param: sine::LEVEL, value: 0.9, done: true });
    studio.sound(BEAT);
    studio.run(Action::Stop);
    assert!(studio.app.doc().automation.is_empty(), "no automation track was made");
    assert_eq!(studio.app.doc().module(sine).unwrap().params[sine::LEVEL], 0.9, "the knob stays where it was put");
}

// ---- Projects from before the letters

/// Writes the project to a file with a change made to its document by hand, and opens that file.
fn reopened(studio: &mut Studio, change: impl FnOnce(&mut serde_json::Value)) {
    let mut document = serde_json::to_value(studio.app.doc()).unwrap();
    change(&mut document);
    let file = studio.folder.join("Old.noot");
    noot_storage::save(&file, &document).unwrap();
    studio.run(Action::Discard(Box::new(Action::Open(file))));
    studio.app.wait();
    studio.run(Action::ShowTab(Tab::Pattern));
}

#[test]
fn a_switch_that_a_letter_moved_across_its_travel_gets_a_table_that_chooses_as_before() {
    let (mut studio, _) = with_a_pattern();
    let filter = studio.add("noot.filter");
    let kind = ParamRef { module: filter, param: filter::KIND };
    studio.run(Action::AssignLetter { letter: 'A', target: kind, alone: false });
    // As the upgrade of an old project writes it: the full range of the knob.
    reopened(&mut studio, |document| {
        document["letters"]["A"]["moves"][0]["how"] = serde_json::to_value(How::FULL).unwrap();
    });
    let table = how(&studio, 'A', kind);
    // Each position has the values that were nearest to it on the travel of the knob.
    assert_eq!(table.values_of(0), [(0x00, 0x3F)]);
    assert_eq!(table.values_of(1), [(0x40, 0xBF)]);
    assert_eq!(table.values_of(2), [(0xC0, 0xFF)]);
}

#[test]
fn a_parameter_column_that_got_no_letter_is_still_typed_into_and_taken_away() {
    let (mut studio, sine) = with_a_column();
    // A project with more than 26 settings in parameter columns keeps the rest as they were.
    reopened(&mut studio, |document| {
        let column = serde_json::json!({ "module": sine, "param": sine::ATTACK, "cells": { "2": 64 } });
        document["patterns"][0]["columns"] = serde_json::json!([column]);
    });
    let pattern = studio.app.pattern().unwrap().clone();
    assert_eq!(studio.app.column_name(&pattern.columns[0]), "Sine attack");
    assert_eq!(pattern.value_columns(), 2, "after the column of the letter A");

    studio.run(Action::SetCursor { cursor: at(0, COLUMN + 1, 1), select: false });
    assert_eq!(studio.app.letter_at_cursor(), None);
    studio.run(Action::Type('F'));
    studio.run(Action::Type('F'));
    assert_eq!(studio.app.pattern().unwrap().columns[0].cells.get(&0), Some(&0xFF));
    assert!(studio.app.status.starts_with("Sine attack goes to "), "{}", studio.app.status);

    studio.run(Action::RemoveParamColumn(0));
    assert!(studio.app.pattern().unwrap().columns.is_empty());
    assert_eq!(studio.app.undo_label(), Some("Remove the column for Sine attack"));
    assert_eq!(studio.app.view.cursor.track, COLUMN, "the cursor is in the column that is left");
}
