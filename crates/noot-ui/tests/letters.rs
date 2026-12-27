//! Letters on the screen: letter columns in the pattern editor, the letters in the menu of
//! a knob, the Letters tab, and the switch in the song editor.

mod common;

use common::Display;
use egui::{Key, Modifiers, Pos2, pos2, vec2};
use noot_app::{Action, Cursor, Tab};
use noot_doc::{Curve, How, Id, ParamRef};
use noot_modules::{filter, sine};

/// A sine called Lead with one pattern of four tracks, shown in the pattern editor, and a
/// filter beside it. Returns (display, sine, filter).
fn with_a_pattern() -> (Display, Id, Id) {
    let mut display = Display::new();
    let filter = display.add("noot.filter", [500.0, 200.0]);
    let sine = display.add("noot.sine", [200.0, 200.0]);
    display.run(Action::RenameModule { id: sine, name: "Lead".into() });
    display.run(Action::AddPattern(sine));
    display.run(Action::ShowTab(Tab::Pattern));
    (display, sine, filter)
}

fn level(sine: Id) -> ParamRef {
    ParamRef { module: sine, param: sine::LEVEL }
}

/// The same. The letter A moves the level of the sine, and the pattern has a column of A
/// with the cursor on its first digit.
fn with_a_column() -> (Display, Id) {
    let (mut display, sine, _) = with_a_pattern();
    display.run(Action::AssignLetter { letter: 'A', target: level(sine), alone: false });
    display.run(Action::LetterColumn('A'));
    (display, sine)
}

/// The first column of values comes after the four tracks.
const COLUMN: usize = 4;

fn cursor(row: u32, track: usize, part: usize) -> Cursor {
    Cursor { row, track, part }
}

/// What is written in the column of A: (row, value).
fn cells(display: &Display) -> Vec<(u32, u8)> {
    display.app.pattern().unwrap().letters[&'A'].iter().map(|(row, value)| (*row, *value)).collect()
}

/// The button of a letter in a grid of the 26 letters, which stands under this heading.
fn letter_under(display: &Display, heading: &str, letter: char) -> Pos2 {
    let heading = display.find(heading);
    let near = |at: &Pos2| at.y > heading.y && at.y < heading.y + 70.0 && at.x > heading.x - 20.0;
    let found = display.all(&letter.to_string()).into_iter().find(near);
    found.unwrap_or_else(|| panic!("no button for {letter}"))
}

/// The middle of the knob in the panel that has this name under it.
fn knob_in_the_panel(display: &Display, name: &str) -> Pos2 {
    *display.all(name).last().unwrap() - vec2(0.0, 25.0)
}

// ---- The pattern editor

#[test]
fn the_panel_of_a_pattern_has_the_letters_and_says_how_to_add_a_column() {
    let (display, _, _) = with_a_pattern();
    assert!(display.shows("LETTERS"));
    assert!(display.shows("A letter column moves settings of modules"));
    assert!(!display.shows("PARAMETER COLUMNS"), "the letters took their place");
}

#[test]
fn a_click_on_a_letter_in_the_panel_gives_the_pattern_a_column_and_a_second_click_takes_it_away() {
    let (mut display, sine, _) = with_a_pattern();
    display.run(Action::AssignLetter { letter: 'A', target: level(sine), alone: false });
    display.settle();
    display.click(letter_under(&display, "LETTERS", 'A'));
    assert!(display.app.pattern().unwrap().letters.contains_key(&'A'));
    assert_eq!(display.app.view.cursor, cursor(0, COLUMN, 1), "the cursor is in the new column");
    assert!(display.shows("LEVEL"), "the heading of the column: the first setting of the letter");
    assert!(display.shows("Undo: Add a column of A"));

    display.click(letter_under(&display, "LETTERS", 'A'));
    assert!(display.app.pattern().unwrap().letters.is_empty());
    assert!(!display.shows("LEVEL"));
}

#[test]
fn the_heading_of_a_letter_column_is_the_name_of_the_letter() {
    let (mut display, _) = with_a_column();
    display.run(Action::NameLetter { letter: 'A', name: "Sweep".into() });
    display.settle();
    assert!(display.shows("SWEEP") && !display.shows("LEVEL"));
}

#[test]
fn digits_typed_in_a_letter_column_are_shown_in_it_and_letters_play_no_notes() {
    let (mut display, _) = with_a_column();
    display.press(Key::Num8);
    display.press(Key::C);
    assert_eq!(cells(&display), [(0, 0x8C)], "C is a digit here, not a note");
    assert!(display.shows("8C"));
    assert!(display.shows("A is 8C: Lead level 55 %"));
    assert_eq!(display.app.view.cursor, cursor(1, COLUMN, 1));

    display.press(Key::Z);
    assert_eq!(cells(&display), [(0, 0x8C)]);
    assert!(display.app.pattern().unwrap().tracks.iter().all(|track| track.cells.is_empty()), "no note was written");
}

#[test]
fn a_click_on_a_cell_of_a_letter_column_puts_the_cursor_on_its_digit() {
    let (mut display, _) = with_a_column();
    let (level, row_8) = (display.find("LEVEL").x, display.find("08").y);
    display.click(pos2(level - 4.0, row_8));
    assert_eq!(display.app.view.cursor, cursor(8, COLUMN, 1), "the first digit");
    display.click(pos2(level + 4.0, row_8));
    assert_eq!(display.app.view.cursor, cursor(8, COLUMN, 2), "and the second");

    let track_4_note = display.all("NOTE")[3].x;
    display.click(pos2(track_4_note, row_8));
    assert_eq!(display.app.view.cursor, cursor(8, 3, 0), "the tracks are still where a click finds them");
}

#[test]
fn the_arrow_keys_walk_from_the_last_track_into_a_letter_column_and_the_full_stop_empties_its_cell() {
    let (mut display, _) = with_a_column();
    display.run(Action::SetCursor { cursor: cursor(0, 3, 5), select: false });
    display.press(Key::ArrowRight);
    assert_eq!(display.app.view.cursor, cursor(0, COLUMN, 1));
    display.press(Key::Num4);
    display.press(Key::Num0);
    assert_eq!(cells(&display), [(0, 0x40)]);

    display.press(Key::ArrowUp);
    display.press(Key::Period);
    assert_eq!(cells(&display), []);
    assert!(!display.shows("40"));
}

#[test]
fn a_cell_with_a_value_is_dragged_up_for_more() {
    let (mut display, _) = with_a_column();
    display.press(Key::Num4);
    display.press(Key::Num0);
    let cell = display.find("40");
    display.drag(cell, cell - vec2(0.0, 40.0));
    let [(0, value)] = cells(&display)[..] else { panic!("one cell: {:?}", cells(&display)) };
    assert!(value > 0x40, "up is more: {value:02X}");
}

#[test]
fn the_panel_says_what_the_letter_at_the_cursor_moves_and_who_has_it() {
    let (mut display, _) = with_a_column();
    assert!(display.shows("AT THE CURSOR"));
    assert!(display.shows("Lead level"), "the setting, with its module");
    assert!(display.shows("0 % - 100 %"), "and where 00 and FF put it");
    assert!(display.shows("Who has A") && display.shows("1 Lead"));
    assert!(display.shows("Nothing plays"));

    // In a track of notes the panel says nothing of a letter.
    display.run(Action::SetCursor { cursor: cursor(0, 0, 0), select: false });
    display.settle();
    assert!(!display.shows("AT THE CURSOR"));
}

#[test]
fn edit_letter_goes_to_the_letters_tab_with_that_letter_chosen() {
    let (mut display, _, _) = with_a_pattern();
    display.run(Action::LetterColumn('C'));
    display.settle();
    assert!(display.shows("It moves nothing yet. The menu of a knob"));
    display.click_on("Edit letter");
    assert_eq!((display.app.view.tab, display.app.view.letter), (Tab::Letters, 'C'));
    assert!(display.shows("What C moves"));
}

#[test]
fn a_column_whose_settings_all_have_automation_tracks_says_song_in_its_heading_in_song_mode() {
    let (mut display, sine) = with_a_column();
    display.run(Action::AddAutomation { module: sine, param: sine::LEVEL });
    display.settle();
    assert!(!display.shows("SONG"), "in pattern mode the automation tracks do nothing");
    display.run(Action::SetSongMode(true));
    display.run(Action::ShowTab(Tab::Pattern));
    display.run(Action::SetSongMode(true));
    display.settle();
    assert!(display.shows("SONG"));
    assert!(display.shows("automation track"), "the panel says which setting the song has");
}

// ---- The menu of a knob

#[test]
fn the_menu_of_a_knob_has_the_letters_and_a_click_gives_the_setting_to_one() {
    let mut display = Display::new();
    let sine = display.add("noot.sine", [200.0, 100.0]);
    display.right_click(knob_in_the_panel(&display, "LEVEL"));
    assert!(display.shows("LETTER"));
    assert!(display.shows("Click: give or take. Shift and click: only this setting"));
    display.click(letter_under(&display, "LETTER", 'B'));
    assert_eq!(display.app.letters_of(sine, sine::LEVEL), ['B']);
    assert!(display.shows("Sine level is in the letter B. No pattern has a column of it yet"));
    assert!(display.shows("B"), "the knob has the letter beside its name");

    // A second click takes it out again.
    display.right_click(knob_in_the_panel(&display, "LEVEL"));
    display.click(letter_under(&display, "LETTER", 'B'));
    assert!(display.app.letters_of(sine, sine::LEVEL).is_empty());
}

#[test]
fn a_click_with_shift_on_a_letter_in_the_menu_of_a_knob_clears_the_letter_first() {
    let mut display = Display::new();
    let sine = display.add("noot.sine", [200.0, 100.0]);
    let attack = ParamRef { module: sine, param: sine::ATTACK };
    display.run(Action::AssignLetter { letter: 'A', target: attack, alone: false });
    display.run(Action::NameLetter { letter: 'A', name: "Old".into() });
    display.settle();
    display.right_click(knob_in_the_panel(&display, "LEVEL"));
    display.click_with(Modifiers::SHIFT, letter_under(&display, "LETTER", 'A'));
    let letter = display.app.doc().letters[&'A'].clone();
    let moves: Vec<ParamRef> = letter.moves.iter().map(|assignment| assignment.target).collect();
    assert_eq!((moves, letter.name.as_str()), (vec![level(sine)], ""));
    assert!(display.shows("Undo: Give the letter A only Sine level"));
}

// ---- The Letters tab

/// The Letters tab with the letter A, which moves the level of a sine called Lead and the
/// kind of a filter. A pattern of the sine has a column of A.
fn on_the_letters_tab() -> (Display, Id, Id) {
    let (mut display, sine, filter) = with_a_pattern();
    display.run(Action::AssignLetter { letter: 'A', target: level(sine), alone: false });
    let kind = ParamRef { module: filter, param: filter::KIND };
    display.run(Action::AssignLetter { letter: 'A', target: kind, alone: false });
    display.run(Action::LetterColumn('A'));
    display.run(Action::ShowLetter('A'));
    display.settle();
    (display, sine, filter)
}

fn how(display: &Display, target: ParamRef) -> How {
    let letter = &display.app.doc().letters[&'A'];
    letter.moves.iter().find(|assignment| assignment.target == target).unwrap().how.clone()
}

#[test]
fn the_letters_tab_lists_the_26_letters_and_what_the_chosen_one_moves() {
    let (mut display, _, _) = on_the_letters_tab();
    assert!(display.shows("1 of 26 in use"));
    assert_eq!(display.count("free"), 25);
    assert!(display.shows("2 settings - 1 pattern"));
    assert!(display.shows("What A moves") && display.shows("2 settings"));
    assert!(display.shows("level") && display.shows("type"));
    assert!(display.shows("low pass") && display.shows("band pass") && display.shows("high pass"));
    assert!(display.shows("every other value"), "the default position of the switch");
    assert_eq!(display.over_each_other(), Vec::<String>::new());

    // A click on another letter shows that one.
    display.click(display.all("free")[0] - vec2(40.0, 0.0));
    assert_ne!(display.app.view.letter, 'A');
    assert!(display.starting("It moves nothing yet. Give it a setting with + Setting").0.ends_with("choose a letter."));
}

#[test]
fn a_letter_is_named_on_the_letters_tab() {
    let (mut display, _, _) = on_the_letters_tab();
    display.click(display.find("NAME") + vec2(40.0, 24.0));
    display.type_text("Sweep");
    display.press(Key::Enter);
    assert_eq!(display.app.doc().letters[&'A'].name, "Sweep");
    assert!(display.shows("Undo: Name the letter A"));
}

#[test]
fn the_curve_and_the_inverse_switch_of_a_setting_are_set_on_the_letters_tab() {
    let (mut display, sine, _) = on_the_letters_tab();
    display.click_on("Exp");
    display.click_on("Inverse");
    let expected = How::Range { min: 0.0, max: 1.0, curve: Curve::Exp, inverse: true };
    assert_eq!(how(&display, level(sine)), expected);
    assert!(display.shows("Undo: Change how A moves Lead level"));
}

#[test]
fn the_min_of_a_range_is_turned_up_on_its_dial() {
    let (mut display, sine, _) = on_the_letters_tab();
    let dial = display.find("MIN") + vec2(30.0, 0.0);
    display.drag(dial, dial - vec2(0.0, 60.0));
    let How::Range { min, max, .. } = how(&display, level(sine)) else { panic!("a range") };
    assert!(min > 0.2 && max == 1.0, "the min went up and the max stayed: {min} {max}");
}

#[test]
fn the_values_that_choose_a_position_of_a_switch_are_typed_on_the_letters_tab() {
    let (mut display, _, filter) = on_the_letters_tab();
    let kind = ParamRef { module: filter, param: filter::KIND };
    // The field of the third position, beside its name.
    display.click(display.find("high pass") + vec2(200.0, 0.0));
    display.press_with(Modifiers::COMMAND, Key::A);
    display.type_text("80-FF");
    display.press(Key::Enter);
    assert_eq!(how(&display, kind).values_of(2), [(0x80, 0xFF)]);
}

#[test]
fn a_setting_is_added_to_a_letter_and_taken_out_of_it_on_the_letters_tab() {
    let (mut display, sine, filter) = on_the_letters_tab();
    display.click_on("+ Setting");
    assert!(display.shows("in this letter"));
    display.click_on("resonance");
    let resonance = ParamRef { module: filter, param: filter::RESONANCE };
    let moves = |display: &Display| -> Vec<ParamRef> {
        display.app.doc().letters[&'A'].moves.iter().map(|assignment| assignment.target).collect()
    };
    assert_eq!(moves(&display).last(), Some(&resonance));

    // The x of the first setting.
    display.click(display.beside("level", "x"));
    assert!(!moves(&display).contains(&level(sine)));
}

#[test]
fn the_slider_try_moves_the_settings_of_the_letter() {
    let (mut display, sine, _) = on_the_letters_tab();
    // The sine is wired, and has run: a module that has not run yet takes the values of the project.
    display.run(Action::AddLink { from: sine, to: display.main_out() });
    display.play_on(2048);
    display.play_on(2048);
    let slider = display.find("TRY") + vec2(40.0, 23.0);
    display.click(slider);
    let said = display.app.status.clone();
    assert!(said.starts_with("A at "), "{said}");
    display.play_on(2048);
    display.play_on(2048);
    let level = display.app.moved(sine, sine::LEVEL).expect("the level is moved");
    assert!(level < 0.2, "the click was near the left end of the slider: {level}");
    assert_eq!(display.app.doc().module(sine).unwrap().params[sine::LEVEL], 0.5, "the knob is not turned");
}

#[test]
fn the_letters_tab_says_who_has_the_letter_and_opens_a_pattern_at_its_column() {
    let (mut display, _, _) = on_the_letters_tab();
    assert!(display.shows("WHO HAS A") && display.shows("COLUMNS OF A"));
    assert!(display.shows("0 cells"));
    // The toolbar has an Open of its own, for files: this one is beside the pattern.
    display.click(display.beside("0 cells", "Open"));
    assert_eq!(display.app.view.tab, Tab::Pattern);
    assert_eq!(display.app.letter_at_cursor(), Some('A'));
}

#[test]
fn the_order_of_the_owners_of_a_letter_is_changed_with_up_and_down() {
    let (mut display, sine, _) = on_the_letters_tab();
    let second = display.add("noot.sine", [200.0, 400.0]);
    display.run(Action::AddPattern(second));
    display.run(Action::LetterColumn('A'));
    display.run(Action::ShowLetter('A'));
    display.settle();
    assert_eq!(display.app.doc().owners_of('A'), [sine, second]);
    display.click_on("down");
    assert_eq!(display.app.doc().owners_of('A'), [second, sine]);
    display.click_on("up");
    assert_eq!(display.app.doc().owners_of('A'), [sine, second]);
}

#[test]
fn clear_the_letter_takes_its_settings_and_leaves_its_columns() {
    let (mut display, _, _) = on_the_letters_tab();
    display.click_on("Clear the letter");
    assert!(display.app.doc().letters[&'A'].moves.is_empty());
    assert!(display.shows("The letter A is cleared. Its column stays in 1 pattern, and moves nothing"));
}

// ---- The song editor

#[test]
fn the_song_editor_has_the_switch_knobs_to_automation_tracks_in_both_its_views() {
    let (mut display, _, _) = with_a_pattern();
    display.run(Action::ShowTab(Tab::Song));
    display.settle();
    display.click_on("Knobs to automation tracks");
    assert!(display.app.doc().knobs_to_tracks);
    display.run(Action::ShowLauncher(true));
    display.settle();
    display.click_on("Knobs to automation tracks");
    assert!(!display.app.doc().knobs_to_tracks);
}

#[test]
fn an_automation_track_has_the_letters_of_its_setting_on_its_head_and_says_that_they_rest() {
    let (mut display, sine, _) = with_a_pattern();
    display.run(Action::AssignLetter { letter: 'A', target: level(sine), alone: false });
    display.run(Action::AddAutomation { module: sine, param: sine::LEVEL });
    display.run(Action::ShowTab(Tab::Song));
    display.settle();
    let mark = display.find("A");
    display.rest_on(mark);
    assert!(display.shows("While the song plays, this track has Lead level. The letter A does not move it."));
}

// ---- The module editor

#[test]
fn a_knob_that_a_letter_moves_has_the_letter_beside_it() {
    let mut display = Display::new();
    let sine = display.add("noot.sine", [200.0, 100.0]);
    assert_eq!(display.count("A"), 0);
    display.run(Action::AssignLetter { letter: 'A', target: level(sine), alone: false });
    display.settle();
    // On the box, and in the panel of the module beside the floor.
    assert_eq!(display.count("A"), 2);
    let on_the_box = display.all("A")[0];
    let knob = display.all("LEVEL")[0] - vec2(0.0, 23.0);
    assert!((on_the_box - knob).length() < 30.0, "beside the knob of the level: {on_the_box:?} {knob:?}");
}

// ---- Narrow windows

#[test]
fn in_a_narrow_window_the_letters_tab_has_room_for_the_name_and_for_every_button() {
    let (mut display, _, _) = on_the_letters_tab();
    display.run(Action::NameLetter { letter: 'A', name: "Sweep".into() });
    display.size = vec2(1200.0, 720.0);
    display.settle();
    assert_eq!(display.over_each_other(), Vec::<String>::new());
    // In the list and in the field of the name.
    assert_eq!(display.count("Sweep"), 2);
    let panel = display.find("WHO HAS A").x;
    for button in ["Clear the letter", "+ Setting", "Inverse", "every other value"] {
        assert!(display.find(button).x < panel - 40.0, "{button} is left of the panel");
    }
}

#[test]
fn in_a_low_window_the_panel_of_a_pattern_scrolls_down_to_what_is_under_the_letters() {
    let (mut display, _) = with_a_column();
    display.size = vec2(1280.0, 720.0);
    display.settle();
    let edge = display.size.y - 60.0;
    let under = display.find("FOLLOW CHORDS").y;
    assert!(under > edge, "the window is too low for it: {under}");
    display.scroll(display.find("PATTERN") + vec2(0.0, 200.0), under - edge + 120.0);
    let now = display.find("FOLLOW CHORDS").y;
    assert!(now < edge, "the wheel brings it into view: {now}");
}

#[test]
fn in_a_narrow_window_the_tools_of_the_song_editor_keep_every_button() {
    let (mut display, _, _) = with_a_pattern();
    display.run(Action::ShowTab(Tab::Song));
    display.size = vec2(1200.0, 720.0);
    display.settle();
    assert_eq!(display.over_each_other(), Vec::<String>::new());
    for button in ["Knobs to automation tracks", "Follow", "Loop", "Chord editor", "Fit"] {
        assert!(display.find(button).x < display.size.x - 20.0, "{button} is in the window");
    }
}
