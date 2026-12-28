//! The looper and the routing matrix on the screen: in the panel, on their boxes and on the
//! view of the loop station.

mod common;

use common::{Display, SCREEN};
use egui::{Modifiers, Pos2, vec2};
use noot_app::{Action, Selected, TEMPLATES, Tab};
use noot_doc::{ControllerKind, Id};
use noot_module_api::looper::{EMPTY, PLAYING, RECORDING};

fn station() -> Display {
    let mut display = Display::new();
    let template = TEMPLATES.iter().position(|template| template.name == "Loop station").unwrap();
    display.run(Action::CreateProject { template, name: String::new(), beside: false });
    display.settle();
    display
}

fn of_kind(display: &Display, kind: &str) -> Id {
    display.app.doc().modules.iter().find(|module| module.kind == kind).unwrap().id
}

/// What a slot of the looper does, after the engine has heard of what was pressed.
fn does(display: &mut Display, slot: usize) -> u32 {
    display.play_on(48_000);
    display.settle();
    display.app.loop_now(of_kind(display, "noot.looper"), slot).unwrap().does
}

/// The place of the first of these words, from the top to the bottom.
fn first(display: &Display, words: &str) -> Pos2 {
    display.all(words).into_iter().min_by(|a, b| a.y.total_cmp(&b.y)).unwrap()
}

#[test]
fn a_loop_is_recorded_played_and_cleared_with_the_buttons_of_its_slot() {
    let mut display = station();
    let looper = of_kind(&display, "noot.looper");
    display.run(Action::Select(Selected::Module(looper)));
    // The signs of record and play are to the left of the first "Add".
    let add = first(&display, "Add");
    display.click(add - vec2(90.0, 0.0));
    assert_eq!(does(&mut display, 0), RECORDING);
    assert!(display.shows("Recording"));
    display.click(add - vec2(61.0, 0.0));
    assert_eq!(does(&mut display, 0), PLAYING);

    // It is kept as a take: the engine is asked for the sound, and gives it a block later.
    display.play_on(4096);
    display.play_on(4096);
    display.app.wait();
    display.settle();
    display.click(first(&display, "Takes"));
    assert!(display.shows("TAKES OF SLOT 1") && display.shows("Take 1") && display.shows("in the slot"));
    display.click_on("Put the loop in a new sample player");
    assert!(display.app.doc().modules.iter().any(|module| module.kind == "noot.sampler"));

    display.run(Action::Select(Selected::Module(looper)));
    display.click(first(&display, "Clear"));
    assert_eq!(does(&mut display, 0), EMPTY);
    assert_eq!(display.app.takes(looper, 0).len(), 1, "the take is still there");
}

#[test]
fn the_speed_and_the_direction_of_a_slot_are_chips_beside_its_wave() {
    use noot_modules::looper::{BACKWARDS, SPEED};
    let mut display = station();
    let looper = of_kind(&display, "noot.looper");
    display.run(Action::Select(Selected::Module(looper)));
    let value = |display: &Display, param: usize| display.app.doc().module(looper).unwrap().params[param];
    assert_eq!((value(&display, SPEED), value(&display, BACKWARDS)), (1.0, 0.0));
    display.click(first(&display, "x1"));
    display.click(first(&display, "REV"));
    assert_eq!((value(&display, SPEED), value(&display, BACKWARDS)), (2.0, 1.0));
    assert!(display.shows("x2"));
    assert!(!display.shows("SPEED 1"), "they are not shown a second time, as knobs");
}

#[test]
fn a_square_of_the_grid_is_switched_with_a_click_and_set_with_a_drag() {
    let mut display = station();
    let matrix = of_kind(&display, "noot.matrix");
    display.run(Action::Select(Selected::Module(matrix)));
    let level = |display: &Display, square: usize| display.app.doc().module(matrix).unwrap().params[square];
    assert_eq!([0, 1, 2, 3].map(|square| level(&display, square)), [0.0, 0.0, 0.0, 100.0]);
    // Each way is named after the group it goes to, and each row after what comes in.
    let square = |display: &Display, way: &str, row: &str| {
        Pos2::new(first(display, way).x, display.all(row).into_iter().max_by(|a, b| a.x.total_cmp(&b.x)).unwrap().y)
    };
    let echo = square(&display, "DUB ECHO", "LOOPER 1");
    display.click(echo);
    assert_eq!(level(&display, 0), 100.0);
    display.click(echo);
    assert_eq!(level(&display, 0), 0.0);
    display.drag(echo, echo + vec2(20.0, 0.0));
    assert!((10.0..90.0).contains(&level(&display, 0)), "{}", level(&display, 0));
}

#[test]
fn the_loop_station_is_played_from_its_view_with_the_lock_on() {
    let mut display = station();
    let matrix = of_kind(&display, "noot.matrix");
    display.run(Action::ShowTab(Tab::Controllers));
    display.run(Action::ToggleLock);
    display.click(first(&display, "Empty"));
    assert_eq!(does(&mut display, 0), RECORDING);
    assert!(display.shows("Recording"));
    display.click(first(&display, "Recording"));
    assert_eq!(does(&mut display, 0), PLAYING);

    let echo = Pos2::new(first(&display, "DUB ECHO").x, first(&display, "LOOPER 2").y);
    display.click(echo);
    assert_eq!(display.app.doc().module(matrix).unwrap().params[4], 100.0);

    let tempo = display.app.doc().tempo;
    // The lowest of the places that show it: the other is in the bar at the top.
    let shown = display.all(&format!("{tempo:.2}")).into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    display.drag(shown, shown - vec2(0.0, 10.0));
    assert!(display.app.doc().tempo > tempo + 10.0, "{}", display.app.doc().tempo);
}

#[test]
fn the_tempo_controller_nudges_for_as_long_as_it_is_held() {
    let mut display = station();
    display.run(Action::ShowTab(Tab::Controllers));
    let tap = display.all("Tap").into_iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    let faster = tap + vec2(68.0, 0.0);
    display.drag_and_hold(faster, faster + vec2(1.0, 0.0), 3);
    display.settle();
    assert_eq!(display.app.nudging(), 1);
    display.let_go(faster);
    display.settle();
    assert_eq!(display.app.nudging(), 0);
}

#[test]
fn a_looper_a_matrix_and_the_tempo_are_put_on_a_view_from_the_menu() {
    let mut display = station();
    display.run(Action::ShowTab(Tab::Controllers));
    display.run(Action::AddDesk);
    for of in ["Looper", "Routing", "Tempo"] {
        display.click_on("+ Controller");
        display.click(first(&display, of));
    }
    let desk = display.app.desk().unwrap().clone();
    let kinds: Vec<_> = desk.controllers.iter().map(|controller| controller.kind.clone()).collect();
    let (looper, matrix) = (of_kind(&display, "noot.looper"), of_kind(&display, "noot.matrix"));
    assert_eq!(kinds, [ControllerKind::Loops(looper), ControllerKind::Grid(matrix), ControllerKind::Tempo]);
}

// ---- The slots of the routing matrix

/// The matrix of the loop station in the panel. Its grid sends every loop past the effects.
fn with_the_matrix_in_the_panel() -> (Display, Id) {
    let mut display = station();
    let matrix = of_kind(&display, "noot.matrix");
    display.run(Action::Select(Selected::Module(matrix)));
    (display, matrix)
}

/// The button of a slot of the matrix in the panel, by its number.
fn slot(display: &Display, number: &str) -> Pos2 {
    let line = display.find("SLOTS").y;
    let under = |at: &Pos2| at.x > SCREEN.x - 380.0 && at.y > line && at.y < line + 50.0;
    display.all(number).into_iter().find(under).unwrap_or_else(|| panic!("no slot {number} under SLOTS"))
}

/// What was saved to a slot of the matrix, counted from 0: the level of its first square.
fn saved(display: &Display, matrix: Id, slot: usize) -> Option<f32> {
    let module = display.app.doc().module(matrix).unwrap();
    module.saved.get(slot).cloned().flatten().map(|levels| levels[0])
}

fn setting(display: &Display, matrix: Id, param: usize) -> f32 {
    display.app.doc().module(matrix).unwrap().params[param]
}

/// The first square of the grid: how much of the first loop goes to the dub echo.
fn first_square(display: &Display) -> Pos2 {
    let row = display.all("LOOPER 1").into_iter().max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    Pos2::new(first(display, "DUB ECHO").x, row.y)
}

#[test]
fn a_click_on_an_empty_slot_saves_the_grid_there_and_a_click_on_a_saved_slot_plays_it() {
    use noot_modules::matrix::SLOT;
    let (mut display, matrix) = with_the_matrix_in_the_panel();
    display.rest_on(slot(&display, "3"));
    assert!(display.shows("Empty. A click saves here."));
    display.click(slot(&display, "3"));
    assert_eq!((saved(&display, matrix, 2), setting(&display, matrix, SLOT)), (Some(0.0), 3.0));
    assert_eq!(display.app.status, "Routing: saved to slot 3");

    // A square is dragged part of the way. The change is in the grid, and the slot is as it
    // was saved: the switch is at off, so the grid plays.
    let square = first_square(&display);
    display.drag(square, square + vec2(20.0, 0.0));
    let level = setting(&display, matrix, 0);
    assert!((10.0..90.0).contains(&level) && display.shows(&format!("{level:.0}%")));
    assert_eq!((saved(&display, matrix, 2), setting(&display, matrix, SLOT)), (Some(0.0), 0.0));

    // A click on the slot plays it again, and the grid shows what the slot holds.
    display.click(slot(&display, "3"));
    assert_eq!(setting(&display, matrix, SLOT), 3.0);
    assert!(!display.shows(&format!("{level:.0}%")), "the square is empty in the slot");
    assert_eq!(setting(&display, matrix, 0), level, "the grid keeps what it was set to");
}

#[test]
fn a_click_with_shift_saves_over_a_slot_and_its_menu_clears_it() {
    use noot_modules::matrix::SLOT;
    let (mut display, matrix) = with_the_matrix_in_the_panel();
    display.click(slot(&display, "1"));
    display.click(first_square(&display));
    assert_eq!((saved(&display, matrix, 0), setting(&display, matrix, 0)), (Some(0.0), 100.0));

    // Without Shift the click would play the slot. With Shift the grid goes into it.
    display.click_with(Modifiers::SHIFT, slot(&display, "1"));
    assert_eq!((saved(&display, matrix, 0), setting(&display, matrix, SLOT)), (Some(100.0), 1.0));
    display.rest_on(slot(&display, "1"));
    assert!(display.shows("A click plays this slot. Shift and a click saves over it."));

    display.right_click(slot(&display, "1"));
    assert!(display.shows("Save to slot 1"));
    display.click_on("Clear slot 1");
    assert_eq!(saved(&display, matrix, 0), None);
    assert_eq!(display.app.undo_label(), Some("Clear slot 1 of Routing"));
}

#[test]
fn the_switch_of_the_slots_is_a_knob_in_the_panel_with_all_that_a_knob_has() {
    use noot_modules::matrix::SLOT;
    let (mut display, matrix) = with_the_matrix_in_the_panel();
    assert!(display.shows("off"), "no slot is selected in a new matrix");
    let name = display.all("SLOT").into_iter().find(|at| at.x > SCREEN.x - 380.0).unwrap();
    let knob = name - vec2(0.0, 25.0);
    display.drag(knob, knob - vec2(0.0, 150.0));
    assert_eq!(setting(&display, matrix, SLOT), 8.0, "all the way up is the last slot");
    display.double_click(knob);
    assert_eq!(setting(&display, matrix, SLOT), 0.0, "a double click puts it back at off");
    // It is the one place where the switch is shown.
    assert!(!display.shows("SETTINGS"));
    display.right_click(knob);
    assert!(display.shows("LETTER") && display.shows("Automation track in the song"));
}
