//! The visualizers on the floor and in the panel: a box that shows a picture of the sound
//! that goes through it.

mod common;

use common::Display;
use egui::{Pos2, vec2};
use noot_app::{Action, Selected};
use noot_doc::Id;
use noot_module_api::picture::{oscilloscope, ridges, spectrogram, spectrum, stereo_scope, sunburst};

/// How large the box of a new spectrum is.
const NEW: [f32; 2] = [340.0, 220.0];

/// A new project with a spectrum on the floor, left of the main output. Nothing is selected,
/// so the panel beside the floor is shut.
fn with_a_spectrum() -> (Display, Id) {
    let mut display = Display::new();
    let spectrum = display.add("noot.spectrum", [60.0, 80.0]);
    display.run(Action::Select(Selected::Nothing));
    (display, spectrum)
}

/// The corner of the spectrum that is dragged: the bottom right of its box, found from its
/// M button, for a box that is this tall.
fn corner(display: &Display, tall: f32) -> Pos2 {
    display.all("M")[0] + vec2(45.0 - 6.0, tall - 13.0 - 6.0)
}

/// Sets a setting of a module. While sound goes through a module, its picture takes a new
/// setting in with the next sound.
fn set(display: &mut Display, module: Id, param: usize, value: f32) {
    display.run(Action::SetParam { module, param, value, done: true });
}

fn size(display: &Display, module: Id) -> [f32; 2] {
    display.app.doc().module(module).unwrap().size
}

#[test]
fn the_box_of_a_visualizer_shows_its_picture_in_the_place_of_knobs() {
    let (display, _) = with_a_spectrum();
    // The lines of the picture have their names: three frequencies and the levels under full level.
    for name in ["100", "1k", "10k", "-30", "-60"] {
        assert_eq!(display.count(name), 1, "{name}");
    }
    for setting in ["TILT", "FALL", "RANGE"] {
        assert!(!display.shows(setting), "{setting} is a setting of the full view");
    }
}

#[test]
fn the_full_view_of_a_visualizer_has_the_picture_over_its_settings() {
    let (mut display, spectrum) = with_a_spectrum();
    display.run(Action::Select(Selected::Module(spectrum)));
    assert_eq!(display.count("1k"), 2, "on the box and in the panel");
    assert!(display.shows("PICTURE"));
    for setting in ["DETAIL", "PEAKS", "FREEZE", "TILT", "FALL", "RANGE"] {
        assert!(display.shows(setting), "{setting}");
    }
    // The picture is over the settings.
    let pictures = display.all("1k");
    assert!(pictures[1].y < display.find("DETAIL").y);
}

#[test]
fn the_corner_of_the_box_is_dragged_to_make_the_picture_larger_and_one_undo_puts_it_back() {
    let (mut display, spectrum) = with_a_spectrum();
    assert_eq!(size(&display, spectrum), [0.0, 0.0], "a new box is as large as a new box of its kind");
    let (grip, name) = (corner(&display, NEW[1]), display.find("10k"));
    display.drag(grip, grip + vec2(100.0, 60.0));
    assert_eq!(size(&display, spectrum), [NEW[0] + 100.0, NEW[1] + 60.0]);
    // The picture fills the larger box: the line of 10 kHz is further right and its name lower.
    let now = display.find("10k");
    assert!(now.x > name.x + 80.0 && (now.y - name.y - 60.0).abs() < 0.5, "{name} to {now}");
    assert_eq!(display.app.undo_label(), Some("Change the size of Spectrum"));

    display.click_on("Undo");
    assert_eq!(size(&display, spectrum), [0.0, 0.0], "the whole drag is one step");
    assert_eq!(display.find("10k"), name);
}

#[test]
fn a_box_is_made_no_smaller_than_the_box_of_another_module() {
    let (mut display, spectrum) = with_a_spectrum();
    let grip = corner(&display, NEW[1]);
    display.drag(grip, grip - vec2(320.0, 200.0));
    assert_eq!(size(&display, spectrum), noot_app::BOX_SIZES[0]);
}

#[test]
fn the_corner_says_what_it_is_for_when_the_pointer_rests_on_it() {
    let (mut display, _) = with_a_spectrum();
    display.rest_on(corner(&display, NEW[1]));
    assert!(display.shows("Drag to make the picture larger or smaller"));
}

/// A tone of this many Hz at this level, for half a second.
fn tone(hz: f32, level: f32) -> Vec<f32> {
    (0..24_000).map(|n| level * (n as f32 * hz / 48_000.0 * std::f32::consts::TAU).sin()).collect()
}

/// Links the sound card input to a module, and shuts the panel again.
fn link_the_input_to(display: &mut Display, module: Id) {
    let input = display.add("noot.in", [60.0, 400.0]);
    display.run(Action::AddLink { from: input, to: module });
    display.run(Action::Select(Selected::Nothing));
}

/// The highest point of the line of the spectrum. The line has a point for each of its bands.
fn top_of_the_line(display: &Display) -> Pos2 {
    let line = display.curves.iter().find(|curve| curve.len() == noot_app::visual::LEVELS);
    let line = line.expect("the line of the spectrum");
    line.iter().copied().min_by(|a, b| a.y.total_cmp(&b.y)).unwrap()
}

#[test]
fn the_picture_is_of_the_sound_that_goes_through_the_module() {
    let (mut display, spectrum) = with_a_spectrum();
    link_the_input_to(&mut display, spectrum);
    display.hear(&tone(1000.0, 1.0));
    // The highest point of the line is at the line of 1 kHz, whose name is just right of it.
    let (top, named) = (top_of_the_line(&display), display.find("1k"));
    assert!(top.x < named.x && named.x - top.x < 14.0, "the top is at {top}, and \"1k\" at {named}");
}

#[test]
fn the_spectrum_reads_the_frequency_the_note_and_the_level_under_the_pointer() {
    let (mut display, spectrum) = with_a_spectrum();
    link_the_input_to(&mut display, spectrum);
    display.hear(&tone(1000.0, 1.0));
    assert_eq!(display.containing(" Hz "), Vec::<String>::new(), "nothing is read with the pointer elsewhere");

    display.rest_on(top_of_the_line(&display) + vec2(0.0, 30.0));
    let reads = display.containing(" Hz ");
    let [reads] = reads.as_slice() else { panic!("one reading: {reads:?}") };
    // For example "1002 Hz  B-5  +0.4 dB". The tilt of a new spectrum lifts nothing at 1 kHz.
    let words: Vec<&str> = reads.split_whitespace().collect();
    let (hz, level): (f32, f32) = (words[0].parse().unwrap(), words[3].parse().unwrap());
    assert!((hz - 1000.0).abs() < 30.0 && level.abs() < 1.5, "{reads}");
    assert_eq!((words[1], words[2], words[4]), ("Hz", "B-5", "dB"), "{reads}");
}

#[test]
fn the_oscilloscope_says_when_the_wave_is_at_full_level() {
    let mut display = Display::new();
    let scope = display.add("noot.oscilloscope", [60.0, 80.0]);
    link_the_input_to(&mut display, scope);
    display.hear(&tone(440.0, 0.5));
    assert!(display.shows("20.0 ms") && !display.shows("CLIPS"));
    display.hear(&tone(440.0, 1.0));
    assert!(display.shows("CLIPS"));
}

#[test]
fn the_oscilloscope_says_how_long_its_picture_is_and_names_its_two_waves() {
    let mut display = Display::new();
    let scope = display.add("noot.oscilloscope", [60.0, 80.0]);
    display.run(Action::Select(Selected::Nothing));
    assert!(display.shows("20.0 ms") && display.shows("L") && display.shows("R"));

    set(&mut display, scope, oscilloscope::TIME, 250.0);
    assert!(display.shows("250.0 ms"));
    set(&mut display, scope, oscilloscope::TIME, 1000.0);
    assert!(display.shows("1.00 s"));
    set(&mut display, scope, oscilloscope::SHOW, oscilloscope::SUM);
    assert!(!display.shows("L") && !display.shows("R"), "one wave of both sides has no name");
}

/// The wave of an oscilloscope that shows the sum of a tone over 5 ms: the line with a
/// corner for each of its 240 frames.
fn wave_of(display: &Display) -> Vec<Pos2> {
    display.curves.iter().find(|curve| curve.len() == 240).expect("the wave").clone()
}

fn height_of(wave: &[Pos2]) -> f32 {
    let ys = || wave.iter().map(|at| at.y);
    ys().fold(f32::MIN, f32::max) - ys().fold(f32::MAX, f32::min)
}

#[test]
fn the_zoom_of_an_oscilloscope_makes_the_wave_taller() {
    let mut display = Display::new();
    let scope = display.add("noot.oscilloscope", [60.0, 80.0]);
    link_the_input_to(&mut display, scope);
    set(&mut display, scope, oscilloscope::SHOW, oscilloscope::SUM);
    set(&mut display, scope, oscilloscope::TIME, 5.0);
    display.hear(&tone(440.0, 0.25));
    let plain = height_of(&wave_of(&display));
    set(&mut display, scope, oscilloscope::ZOOM, 6.0206);
    display.hear(&tone(440.0, 0.25));
    let zoomed = height_of(&wave_of(&display));
    assert!((zoomed / plain - 2.0).abs() < 0.01, "6 dB is twice as tall: {plain} to {zoomed}");
}

#[test]
fn a_triggered_oscilloscope_starts_its_wave_at_the_trigger_level_and_marks_the_level() {
    let mut display = Display::new();
    let scope = display.add("noot.oscilloscope", [60.0, 80.0]);
    link_the_input_to(&mut display, scope);
    set(&mut display, scope, oscilloscope::SHOW, oscilloscope::SUM);
    set(&mut display, scope, oscilloscope::TIME, 5.0);
    display.hear(&tone(440.0, 0.5));
    // The wave starts at the middle line, on its way up: up is a smaller number on the screen.
    let wave = wave_of(&display);
    let ys = || wave.iter().map(|at| at.y);
    let middle = (ys().fold(f32::MIN, f32::max) + ys().fold(f32::MAX, f32::min)) / 2.0;
    assert!((wave[0].y - middle).abs() < 2.0 && wave[10].y < wave[0].y, "{:?}", &wave[..3]);
    // One line across the picture for the middle, and one for the trigger level.
    let across = |display: &Display| {
        display.levels.iter().filter(|(_, from, to)| *from <= wave[0].x && *to >= wave[239].x).count()
    };
    let with_the_level = across(&display);

    set(&mut display, scope, oscilloscope::TRIGGER, oscilloscope::FALLING);
    display.hear(&tone(440.0, 0.5));
    let falling = wave_of(&display);
    assert!((falling[0].y - middle).abs() < 2.0 && falling[10].y > falling[0].y, "on its way down");

    set(&mut display, scope, oscilloscope::TRIGGER_LEVEL, 0.25);
    display.hear(&tone(440.0, 0.5));
    let higher = wave_of(&display);
    let quarter = (ys().fold(f32::MIN, f32::max) - ys().fold(f32::MAX, f32::min)) / 4.0;
    assert!((middle - higher[0].y - quarter).abs() < 2.0, "the wave starts at half its height over the middle");

    set(&mut display, scope, oscilloscope::TRIGGER, oscilloscope::OFF);
    display.hear(&tone(440.0, 0.5));
    assert_eq!(across(&display), with_the_level - 1, "with the trigger off, no level is marked");
}

#[test]
fn the_range_of_a_spectrum_is_how_far_down_its_picture_reaches() {
    let (mut display, spectrum) = with_a_spectrum();
    // A new spectrum reaches 90 dB down, with a line every 30 dB.
    assert!(display.shows("-30") && display.shows("-60") && !display.shows("-20"));
    let lower_line = display.find("-60").y;
    set(&mut display, spectrum, spectrum::RANGE, 60.0);
    // 60 dB have a line every 20 dB. The same two lines now stand for higher levels.
    assert!(display.shows("-20") && display.shows("-40") && !display.shows("-30"));
    assert_eq!(display.find("-40").y, lower_line);
}

#[test]
fn the_stereo_scope_names_where_the_left_and_the_right_are_in_its_picture() {
    let mut display = Display::new();
    let scope = display.add("noot.stereo_scope", [60.0, 80.0]);
    display.run(Action::Select(Selected::Nothing));
    // Centre and sides: the left is up to the left and the right is up to the right. The
    // second L and R are the ends of the bar under the picture.
    let (left, right) = (display.find("L"), display.find("R"));
    assert!(left.x < right.x && left.y == right.y, "{left} {right}");
    assert!(display.shows("-1") && display.shows("+1"), "the ends of the bar for how alike the sides are");

    set(&mut display, scope, stereo_scope::SHOW, stereo_scope::LEFT_AND_RIGHT);
    let (left, right) = (display.find("L"), display.find("R"));
    assert!(right.y < left.y && right.x < left.x, "the right side goes up and the left goes across: {left} {right}");
}

/// The lines of the ridges: each has 96 points.
fn ridges_of(display: &Display) -> Vec<Vec<Pos2>> {
    display.curves.iter().filter(|curve| curve.len() == noot_app::visual::RIDGE_POINTS).cloned().collect()
}

#[test]
fn the_ridges_have_as_many_lines_as_they_are_set_to_and_height_makes_their_hills() {
    let mut display = Display::new();
    let ridges = display.add("noot.ridges", [60.0, 80.0]);
    link_the_input_to(&mut display, ridges);
    set(&mut display, ridges, ridges::LINES, 12.0);
    set(&mut display, ridges, ridges::TIME, 500.0);
    display.hear(&tone(1000.0, 1.0));
    let lines = ridges_of(&display);
    assert_eq!(lines.len(), 12);
    let front = lines.iter().max_by(|a, b| a[0].y.total_cmp(&b[0].y)).unwrap();
    assert!(height_of(front) > 20.0, "the tone is a hill: {}", height_of(front));
    // A line further back is higher up in the picture and less wide.
    let back = lines.iter().min_by(|a, b| a[0].y.total_cmp(&b[0].y)).unwrap();
    assert!(back[95].x - back[0].x < front[95].x - front[0].x);

    set(&mut display, ridges, ridges::HEIGHT, 0.0);
    display.hear(&tone(1000.0, 1.0));
    assert!(ridges_of(&display).iter().all(|line| height_of(line) == 0.0), "with no height, every line is flat");
}

#[test]
fn every_position_of_every_switch_of_a_visualizer_draws() {
    let switches: [(&str, usize, usize); 9] = [
        ("noot.oscilloscope", oscilloscope::TRIGGER, 3),
        ("noot.oscilloscope", oscilloscope::SHOW, 2),
        ("noot.spectrum", spectrum::DETAIL, 3),
        ("noot.spectrum", spectrum::PEAKS, 2),
        ("noot.spectrogram", spectrogram::DETAIL, 3),
        ("noot.spectrogram", spectrogram::COLOURS, 4),
        ("noot.stereo_scope", stereo_scope::SHOW, 2),
        ("noot.sunburst", sunburst::COLOURS, 4),
        ("noot.ridges", ridges::SHOW, 2),
    ];
    for (kind, switch, positions) in switches {
        let mut display = Display::new();
        let picture = display.add(kind, [60.0, 80.0]);
        link_the_input_to(&mut display, picture);
        for position in 0..positions {
            set(&mut display, picture, switch, position as f32);
            display.hear(&tone(220.0, 0.8));
            assert_eq!(display.misfits(), Vec::<String>::new(), "{kind}, switch {switch} at {position}");
        }
    }
}

#[test]
fn each_visualizer_draws_without_sound_and_with_it() {
    let kinds =
        ["noot.oscilloscope", "noot.spectrum", "noot.spectrogram", "noot.stereo_scope", "noot.sunburst", "noot.ridges"];
    let mut display = Display::new();
    let input = display.add("noot.in", [0.0, 500.0]);
    for (i, kind) in kinds.into_iter().enumerate() {
        let picture = display.add(kind, [(i % 3) as f32 * 360.0, (i / 3) as f32 * 320.0 - 300.0]);
        display.run(Action::AddLink { from: input, to: picture });
    }
    assert_eq!(display.misfits(), Vec::<String>::new());
    let tone: Vec<f32> =
        (0..48_000).map(|n| 0.8 * (n as f32 * 220.0 / 48_000.0 * std::f32::consts::TAU).sin()).collect();
    display.hear(&tone);
    assert_eq!(display.misfits(), Vec::<String>::new());
    assert!(display.shows("20.0 ms"), "the oscilloscope says how long its picture is");
}
