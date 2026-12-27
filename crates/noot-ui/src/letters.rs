//! The Letters tab: the 26 letters of the project, and for one of them what it moves, who
//! has it and where its columns are.

use crate::theme::{self, BODY, CAPS, MONO, STRONG, Theme, Turn, menu_heading, menu_row, mix, text};
use egui::{Align2, Color32, Id, Popup, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use noot_app::{Action, App, Cursor, from_knob, show_value, show_values};
use noot_doc::{Assignment, Curve, How, LETTERS, Letter, ParamRef};

/// The width of the list of letters on the left, and of the panel on the right.
const LIST: f32 = 280.0;
const PANEL: f32 = 300.0;
/// How tall the row of a position is in the table of a setting with positions.
const POSITION: f32 = 28.0;

pub fn tools(ui: &Ui, app: &App, theme: &Theme, tools: Rect) {
    let x = crate::heading(ui, theme, tools, "Letters");
    let about = "A letter moves settings of modules from the rows of a pattern. It is the same letter in every \
                 pattern of the project.";
    let letter = app.view.letter;
    let name = app.letter_head(letter);
    let shown = if name.is_empty() { letter.to_string() } else { format!("{letter} - {name}") };
    let right = pos2(tools.right() - 12.0, tools.center().y);
    let shown = text(ui.painter(), right, Align2::RIGHT_CENTER, &shown, MONO, theme.ink[1]);
    let (at, room) = (pos2(x + 14.0, tools.center().y), shown.left() - x - 30.0);
    theme::text_within(ui.painter(), at, Align2::LEFT_CENTER, about, BODY, theme.ink[2], room, 1);
}

pub fn show(ui: &mut Ui, app: &mut App, theme: &Theme, editing: &mut Option<(Id, String)>) {
    let body = ui.max_rect();
    let list = body.with_max_x(body.left() + LIST);
    let panel = body.with_min_x((body.right() - PANEL).max(list.right()));
    let middle = Rect::from_min_max(list.right_top(), panel.left_bottom());
    ui.painter().rect_filled(body, 0.0, theme.m[2]);
    for side in [list, panel] {
        ui.painter().rect_filled(side, 0.0, theme.m[1]);
    }
    let letter = app.view.letter;
    let mut actions = Vec::new();
    letter_list(ui, app, theme, list, &mut actions);
    editor(ui, app, theme, editing, middle, letter, &mut actions);
    side_panel(ui, app, theme, panel, letter, &mut actions);
    ui.painter().vline(list.right() - 0.5, list.y_range(), Stroke::new(1.0, theme.m[4]));
    ui.painter().vline(panel.left() + 0.5, panel.y_range(), Stroke::new(1.0, theme.m[4]));
    for action in actions {
        app.run(action);
    }
}

/// "3 settings", "1 pattern".
fn counted(count: usize, what: &str) -> String {
    if count == 1 { format!("1 {what}") } else { format!("{count} {what}s") }
}

/// The patterns that have a column of a letter. A pattern and its variations are one.
fn columns_of(app: &App, letter: char) -> Vec<std::sync::Arc<noot_doc::Pattern>> {
    let has =
        |pattern: &&std::sync::Arc<noot_doc::Pattern>| pattern.base.is_none() && pattern.letters.contains_key(&letter);
    app.doc().patterns.iter().filter(has).cloned().collect()
}

/// The name of an owner or a module on its colour. Returns where it ends.
fn chip(ui: &Ui, app: &App, theme: &Theme, at: Pos2, id: noot_doc::Id) -> f32 {
    let name = app.name_of(id);
    let colour = crate::tracker::colour_of(app.doc(), theme, id);
    let wide = theme::width(ui.painter(), &name, BODY).min(110.0) + 14.0;
    let rect = Rect::from_min_size(pos2(at.x, at.y - 9.0), vec2(wide, 18.0));
    ui.painter().rect_filled(rect, 9.0, mix(colour, 0.25, theme.m[1]));
    theme::text_within(ui.painter(), rect.center(), Align2::CENTER_CENTER, &name, BODY, theme.ink[0], wide - 10.0, 1);
    rect.right()
}

fn letter_list(ui: &mut Ui, app: &App, theme: &Theme, list: Rect, actions: &mut Vec<Action>) {
    let doc = app.doc().clone();
    let head = list.min + vec2(12.0, 20.0);
    text(ui.painter(), head, Align2::LEFT_CENTER, "Letters", STRONG, theme.ink[0]);
    let used = format!("{} of 26 in use", doc.letters.len());
    text(ui.painter(), pos2(list.right() - 14.0, head.y), Align2::RIGHT_CENTER, &used, BODY, theme.ink[2]);
    let rows = list.with_min_y(list.top() + 38.0);
    crate::scrolled(ui, rows, "letters", 26.0 * 28.0 + 12.0, |ui, origin| {
        for (i, letter) in LETTERS.enumerate() {
            let row = Rect::from_min_size(origin + vec2(8.0, 4.0 + i as f32 * 28.0), vec2(LIST - 22.0, 26.0));
            let response = ui.interact(row, Id::unique(("letter", letter)), Sense::click());
            if app.view.letter == letter {
                ui.painter().rect_filled(row, 5.0, theme.sel2);
                ui.painter().rect_filled(row.with_max_x(row.left() + 3.0), 1.0, theme.sel);
            } else if response.hovered() {
                ui.painter().rect_filled(row, 5.0, theme.m[2]);
            }
            let badge = Rect::from_min_size(row.left_center() + vec2(8.0, -9.0), vec2(18.0, 18.0));
            let of = doc.letters.get(&letter);
            match of {
                Some(_) => theme::letter_badge(ui.painter(), theme, badge, letter, false),
                None => {
                    ui.painter().rect_filled(badge, 4.0, theme.m[3]);
                    let (centre, kind) = (badge.center(), STRONG.size(11.0));
                    text(ui.painter(), centre, Align2::CENTER_CENTER, &letter.to_string(), kind, theme.ink[2]);
                }
            }
            let patterns = columns_of(app, letter).len();
            let counts = match of {
                None => String::new(),
                Some(of) if patterns == 0 => format!("{} - no column", counted(of.moves.len(), "setting")),
                Some(of) => format!("{} - {}", counted(of.moves.len(), "setting"), counted(patterns, "pattern")),
            };
            let right = row.right_center() - vec2(8.0, 0.0);
            let counts = text(ui.painter(), right, Align2::RIGHT_CENTER, &counts, BODY, theme.ink[2]);
            let name = app.letter_head(letter);
            let (name, ink) = match (of, name.is_empty()) {
                (None, _) => ("free", theme.ink[2]),
                (Some(_), true) => ("no setting", theme.ink[2]),
                (Some(_), false) => (name.as_str(), theme.ink[0]),
            };
            let at = pos2(badge.right() + 10.0, row.center().y);
            let room = counts.left() - at.x - 8.0;
            theme::text_within(ui.painter(), at, Align2::LEFT_CENTER, name, BODY, ink, room, 1);
            if response.clicked() {
                actions.push(Action::ShowLetter(letter));
            }
        }
    });
}

/// The value that the slider "Try" of a letter stands at: where it was last put, or the
/// value of the last cell that was played, or the middle.
fn tried(ui: &Ui, app: &App, letter: char) -> u8 {
    let kept: Option<u8> = ui.data(|data| data.get_temp(Id::unique(("try letter", letter))));
    kept.or(app.letter_now(letter)).unwrap_or(0x80)
}

/// Why an assignment does nothing now, or does nothing while the song plays.
fn note_of(app: &App, letter: char, assignment: &Assignment) -> Option<String> {
    let ParamRef { module, param } = assignment.target;
    let name = app.setting_name(module, param);
    if app.setting(module, param).is_none() {
        return Some(format!("The module of this setting is not found. {letter} does not move it."));
    }
    if app.assignment_rests(assignment) {
        return Some(format!("{name} is held in beats. {letter} does not move it until it counts in ms again."));
    }
    app.doc().automation_of(module, param).map(|_| {
        format!("The song has an automation track for {name}. {letter} does not move it while the song plays.")
    })
}

/// How tall the part of the table is for one assignment.
fn height_of(app: &App, letter: char, assignment: &Assignment) -> f32 {
    let positions =
        app.setting(assignment.target.module, assignment.target.param).map_or(0, |p| p.labels.as_slice().len());
    let rows = match assignment.how {
        How::Range { .. } => 106.0,
        How::Positions { .. } => 56.0 + positions as f32 * POSITION,
    };
    rows + if note_of(app, letter, assignment).is_some() { 22.0 } else { 0.0 }
}

fn editor(
    ui: &mut Ui,
    app: &App,
    theme: &Theme,
    editing: &mut Option<(Id, String)>,
    middle: Rect,
    letter: char,
    actions: &mut Vec<Action>,
) {
    let of = app.doc().letters.get(&letter).cloned().unwrap_or_default();
    let table: f32 = of.moves.iter().map(|assignment| height_of(app, letter, assignment)).sum();
    let height = 16.0 + 112.0 + 14.0 + 52.0 + table + 56.0 + 16.0;
    crate::scrolled(ui, middle, "letter editor", height, |ui, origin| {
        let wide = middle.width() - 32.0 - 12.0;
        let head = Rect::from_min_size(origin + vec2(16.0, 16.0), vec2(wide, 112.0));
        head_card(ui, app, theme, editing, head, letter, &of, actions);
        let moves = Rect::from_min_size(head.left_bottom() + vec2(0.0, 14.0), vec2(wide, 52.0 + table + 56.0));
        theme::well(ui.painter(), moves, 8.0, theme.m[1], theme);
        let title = format!("What {letter} moves");
        let title = text(ui.painter(), moves.min + vec2(14.0, 24.0), Align2::LEFT_CENTER, &title, STRONG, theme.ink[0]);
        let count = counted(of.moves.len(), "setting");
        text(ui.painter(), title.right_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, &count, BODY, theme.ink[2]);
        let add = Rect::from_min_size(pos2(moves.right() - 14.0 - 84.0, moves.top() + 12.0), vec2(84.0, 24.0));
        add_setting(ui, app, theme, add, letter, &of, actions);
        let clear = Rect::from_min_size(pos2(add.left() - 8.0 - 116.0, add.top()), vec2(116.0, 24.0));
        let button = theme::button(ui, Id::unique(("clear letter", letter)), clear, "Clear the letter", false, theme);
        let tip = "Takes every setting out of the letter, and its name. Its columns stay, and move nothing";
        if button.on_hover_text(tip).clicked() {
            actions.push(Action::ClearLetter(letter));
        }
        ui.painter().hline(moves.x_range().shrink(14.0), moves.top() + 48.0, Stroke::new(1.0, theme.m[4]));
        let mut y = moves.top() + 52.0;
        let value = tried(ui, app, letter);
        for assignment in &of.moves {
            let rows = height_of(app, letter, assignment);
            let part = Rect::from_min_size(pos2(moves.left() + 14.0, y), vec2(wide - 28.0, rows));
            assignment_rows(ui, app, theme, editing, part, letter, assignment, value, actions);
            ui.painter().hline(part.x_range(), part.bottom() - 0.5, Stroke::new(1.0, theme.m[3]));
            y += rows;
        }
        let how = match of.moves.is_empty() {
            true => {
                "It moves nothing yet. Give it a setting with + Setting, or from the menu of a knob in the \
                     module editor: right-click the knob and choose a letter."
            }
            false => {
                "A setting also comes here from the menu of its knob in the module editor: right-click \
                      the knob and choose a letter. Shift and a click there gives the letter only that setting."
            }
        };
        let (at, room) = (pos2(moves.left() + 14.0, y + 12.0), wide - 28.0);
        theme::text_within(ui.painter(), at, Align2::LEFT_TOP, how, BODY, theme.ink[2], room, 2);
    });
}

/// The letter, its name, the slider that tries it, and the button that clears it.
#[allow(clippy::too_many_arguments)]
fn head_card(
    ui: &mut Ui,
    app: &App,
    theme: &Theme,
    editing: &mut Option<(Id, String)>,
    card: Rect,
    letter: char,
    of: &Letter,
    actions: &mut Vec<Action>,
) {
    theme::well(ui.painter(), card, 8.0, theme.m[1], theme);
    let badge = Rect::from_min_size(card.min + vec2(14.0, 14.0), vec2(44.0, 44.0));
    ui.painter().rect_filled(badge, 8.0, theme.control);
    text(ui.painter(), badge.center(), Align2::CENTER_CENTER, &letter.to_string(), STRONG.size(24.0), Color32::WHITE);
    let x = badge.right() + 14.0;
    text(ui.painter(), pos2(x, card.top() + 20.0), Align2::LEFT_CENTER, "NAME", CAPS.size(8.5), theme.ink[1]);
    let field = Rect::from_min_size(pos2(x, card.top() + 30.0), vec2(200.0, 26.0));
    if let Some(name) = theme::text_field(ui, Id::unique(("letter name", letter)), field, &of.name, editing) {
        actions.push(Action::NameLetter { letter, name });
    }
    // The slider moves the settings of the letter by hand, as a cell of its column does.
    let x = field.right() + 24.0;
    text(ui.painter(), pos2(x, card.top() + 20.0), Align2::LEFT_CENTER, "TRY", CAPS.size(8.5), theme.ink[1]);
    let value = tried(ui, app, letter);
    let slider =
        Rect::from_min_max(pos2(x, card.top() + 32.0), pos2((card.right() - 54.0).max(x + 60.0), card.top() + 54.0));
    let response = ui.interact(slider, Id::unique(("try", letter)), Sense::click_and_drag());
    let track =
        Rect::from_min_max(pos2(slider.left(), slider.center().y - 2.0), pos2(slider.right(), slider.center().y + 2.0));
    ui.painter().rect_filled(track, 2.0, theme.m[5]);
    let handle = slider.left() + slider.width() * value as f32 / 255.0;
    ui.painter().rect_filled(track.with_max_x(handle), 2.0, theme.control);
    let knob = Rect::from_center_size(pos2(handle, slider.center().y), vec2(10.0, 18.0));
    theme::cap(ui.painter(), knob, 3.0, theme);
    let shown = pos2(slider.right() + 12.0, slider.center().y);
    text(ui.painter(), shown, Align2::LEFT_CENTER, &format!("{value:02X}"), MONO.size(14.0), theme.ink[0]);
    if let Some(at) = response.interact_pointer_pos().filter(|_| response.dragged() || response.clicked()) {
        let to = (((at.x - slider.left()) / slider.width()).clamp(0.0, 1.0) * 255.0).round() as u8;
        ui.data_mut(|data| data.insert_temp(Id::unique(("try letter", letter)), to));
        actions.push(Action::TryLetter { letter, value: to });
    }
    let how = "The slider moves the settings of the letter now, so that a range can be set by ear. Nothing is \
               saved, and no pattern is changed. The next cell of the letter takes the settings back.";
    let (at, room) = (pos2(card.left() + 14.0, card.top() + 70.0), card.width() - 28.0);
    theme::text_within(ui.painter(), at, Align2::LEFT_TOP, how, BODY, theme.ink[2], room, 2);
}

/// The button that gives the letter one more setting, from a list of every setting of
/// every module.
fn add_setting(ui: &Ui, app: &App, theme: &Theme, rect: Rect, letter: char, of: &Letter, actions: &mut Vec<Action>) {
    let button = theme::button(ui, Id::unique(("letter setting", letter)), rect, "+ Setting", false, theme);
    Popup::menu(&button).show(|ui| {
        ui.set_min_width(240.0);
        egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
            for module in &app.doc().modules {
                let params = app.descriptor(&module.kind).map_or(&[][..], |d| d.params.as_slice());
                if params.is_empty() {
                    continue;
                }
                menu_heading(ui, theme, &module.name.to_uppercase());
                for (param, about) in params.iter().enumerate() {
                    let target = ParamRef { module: module.id, param };
                    let has = of.moves.iter().any(|assignment| assignment.target == target);
                    let says = if has { "in this letter" } else { "" };
                    if menu_row(ui, theme, about.name.as_str(), says, has) && !has {
                        actions.push(Action::AssignLetter { letter, target, alone: false });
                    }
                }
            }
        });
    });
}

/// One setting of the letter: its name, what the value of the slider does to it, and how
/// the letter moves it.
#[allow(clippy::too_many_arguments)]
fn assignment_rows(
    ui: &mut Ui,
    app: &App,
    theme: &Theme,
    editing: &mut Option<(Id, String)>,
    part: Rect,
    letter: char,
    assignment: &Assignment,
    value: u8,
    actions: &mut Vec<Action>,
) {
    let target = assignment.target;
    let own = Id::unique(("assignment", letter, target.module, target.param));
    let about = app.setting(target.module, target.param);
    let rests = app.assignment_rests(assignment);
    let ink = if rests { theme.ink[2] } else { theme.ink[0] };
    let line = part.top() + 18.0;
    // The first line: the setting, what the value of the slider gives it, and the x.
    let name = chip(ui, app, theme, pos2(part.left(), line), target.module);
    let remove = Rect::from_min_size(pos2(part.right() - 22.0, line - 11.0), vec2(22.0, 22.0));
    let gives =
        app.assignment_value(assignment, value).map_or(String::new(), |gives| format!("at {value:02X}: {gives}"));
    let gives = text(ui.painter(), pos2(remove.left() - 12.0, line), Align2::RIGHT_CENTER, &gives, MONO, ink);
    let setting = about.map_or("?", |about| about.name.as_str());
    let room = gives.left() - name - 16.0;
    theme::text_within(ui.painter(), pos2(name + 8.0, line), Align2::LEFT_CENTER, setting, STRONG, ink, room, 1);
    let button = theme::button(ui, own.with("remove"), remove, "x", false, theme);
    if button.on_hover_text("Takes this setting out of the letter").clicked() {
        actions.push(Action::UnassignLetter { letter, target });
    }
    let mut y = part.top() + 38.0;
    let set = |how: How, done: bool| Action::SetAssignment { letter, target, how, done };
    match (&assignment.how, about) {
        (&How::Range { min, max, curve, inverse }, Some(about)) => {
            let centre = y + 14.0;
            let mut x = part.left();
            // The two ends of the range, each on a dial with its value beside it. Each has
            // half of the line, because a value with its unit can be long.
            let half = (part.width() / 2.0).min(280.0);
            for (end, stands, usual) in [("MIN", min, 0.0), ("MAX", max, 1.0)] {
                text(ui.painter(), pos2(x, centre), Align2::LEFT_CENTER, end, CAPS.size(8.5), theme.ink[1]);
                let dial = pos2(x + 44.0, centre);
                let turned = theme::dial(ui, own.with(end), dial, stands, theme.control, theme, 0.8);
                let shown = show_value(about, from_knob(about, stands));
                let (at, room) = (dial + vec2(20.0, 0.0), half - 76.0);
                theme::text_within(ui.painter(), at, Align2::LEFT_CENTER, &shown, MONO, theme.ink[0], room, 1);
                let to = match turned {
                    Some(Turn::To(to, done)) => Some((to, done)),
                    Some(Turn::Reset) => Some((usual, true)),
                    None => None,
                };
                if let Some((to, done)) = to {
                    let (min, max) = if end == "MIN" { (to, max) } else { (min, to) };
                    actions.push(set(How::Range { min, max, curve, inverse }, done));
                }
                x += half;
            }
            // Under them: the curve between the two ends, and the switch that swaps them.
            let (mut x, centre) = (part.left(), centre + 34.0);
            let curves = Curve::ALL.map(Curve::name);
            let chosen = Curve::ALL.iter().position(|of| *of == curve).unwrap_or(0);
            if let Some(curve) = theme::segmented(ui, pos2(x, centre - 13.0), &curves, chosen, theme) {
                actions.push(set(How::Range { min, max, curve: Curve::ALL[curve], inverse }, true));
            }
            x += theme::segmented_width(ui.painter(), &curves) + 12.0;
            let button = Rect::from_min_size(pos2(x, centre - 12.0), vec2(70.0, 24.0));
            let button = theme::button(ui, own.with("inverse"), button, "Inverse", inverse, theme);
            if button.on_hover_text("With Inverse on, 00 gives the max and FF gives the min").clicked() {
                actions.push(set(How::Range { min, max, curve, inverse: !inverse }, true));
            }
            y += 68.0;
        }
        (How::Positions { values, default }, Some(about)) => {
            let heads = [(0.0, "POSITION"), (150.0, "VALUES THAT CHOOSE IT"), (360.0, "DEFAULT")];
            for (x, head) in heads {
                let at = pos2(part.left() + 14.0 + x, y + 4.0);
                text(ui.painter(), at, Align2::LEFT_CENTER, head, CAPS.size(8.5), theme.ink[1]);
            }
            y += 14.0;
            for (position, label) in about.labels.as_slice().iter().enumerate() {
                let centre = y + POSITION / 2.0;
                let at = pos2(part.left() + 14.0, centre);
                theme::text_within(ui.painter(), at, Align2::LEFT_CENTER, label.as_str(), BODY, theme.ink[0], 130.0, 1);
                let field = Rect::from_min_size(pos2(part.left() + 164.0, y + 1.0), vec2(190.0, POSITION - 4.0));
                let now = show_values(&assignment.how.values_of(position));
                if let Some(text) = theme::text_field(ui, own.with(("values", position)), field, &now, editing) {
                    actions.push(Action::SetPositionValues { letter, target, position, text });
                }
                // The position that every value with no position of its own chooses.
                let radio = Rect::from_center_size(pos2(part.left() + 14.0 + 372.0, centre), vec2(20.0, 20.0));
                let response = ui.interact(radio, own.with(("default", position)), Sense::click());
                ui.painter().circle_stroke(radio.center(), 6.0, Stroke::new(1.2, theme.ink[1]));
                if *default == position {
                    ui.painter().circle_filled(radio.center(), 3.2, theme.accent);
                    let says = pos2(radio.right() + 6.0, centre);
                    text(ui.painter(), says, Align2::LEFT_CENTER, "every other value", BODY, theme.ink[2]);
                }
                if response.on_hover_text("Every value that chooses no other position chooses this one").clicked() {
                    actions.push(set(How::Positions { values: values.clone(), default: position }, true));
                }
                y += POSITION;
            }
            y += 4.0;
        }
        _ => {}
    }
    if let Some(note) = note_of(app, letter, assignment) {
        let at = pos2(part.left() + 14.0, y + 8.0);
        theme::text_within(ui.painter(), at, Align2::LEFT_CENTER, &note, BODY, theme.rec, part.width() - 28.0, 1);
    }
}

/// Who has the letter, where its columns are, and what it does now.
fn side_panel(ui: &mut Ui, app: &App, theme: &Theme, panel: Rect, letter: char, actions: &mut Vec<Action>) {
    let doc = app.doc().clone();
    let of = doc.letters.get(&letter).cloned().unwrap_or_default();
    let order = doc.owners_of(letter);
    let columns = columns_of(app, letter);
    // The settings of the letter that another letter moves too.
    let also: Vec<String> = of
        .moves
        .iter()
        .filter_map(|assignment| {
            let ParamRef { module, param } = assignment.target;
            let others: Vec<String> =
                app.letters_of(module, param).into_iter().filter(|other| *other != letter).map(String::from).collect();
            let name = app.setting_name(module, param);
            match others.len() {
                0 => None,
                1 => Some(format!("{name} is in the letter {} too.", others[0])),
                _ => Some(format!("{name} is in the letters {} too.", others.join(", "))),
            }
        })
        .collect();
    let height = 100.0
        + order.len() as f32 * 30.0
        + 40.0
        + columns.len() as f32 * 28.0
        + 130.0
        + also.len() as f32 * 36.0
        + 60.0;
    crate::scrolled(ui, panel, "letter panel", height, |ui, origin| {
        let at = |x: f32, y: f32| origin + vec2(x, y);
        let right = PANEL - 16.0 - 12.0;
        let mut y = 20.0;
        text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, &format!("WHO HAS {letter}"), CAPS, theme.ink[2]);
        y += 12.0;
        let how = format!(
            "Two patterns that play at once can both have a column of {letter}. The highest owner here has the \
             letter. The cells of the others do nothing for that time."
        );
        theme::text_within(ui.painter(), at(16.0, y), Align2::LEFT_TOP, &how, BODY, theme.ink[2], right - 16.0, 4);
        y += 68.0;
        if order.is_empty() {
            text(
                ui.painter(),
                at(16.0, y + 4.0),
                Align2::LEFT_CENTER,
                "No pattern has a column of it yet.",
                BODY,
                theme.ink[2],
            );
            y += 24.0;
        }
        for (place, owner) in order.iter().enumerate() {
            let row = Rect::from_min_size(at(16.0, y), vec2(right - 16.0, 26.0));
            theme::well(ui.painter(), row, 5.0, theme.m[1], theme);
            let number = (place + 1).to_string();
            text(ui.painter(), row.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, &number, MONO, theme.ink[1]);
            chip(ui, app, theme, row.left_center() + vec2(28.0, 0.0), *owner);
            // Up and down in the order.
            for (b, (label, to, tip)) in
                [("up", place.checked_sub(1), "Higher in the order"), ("down", Some(place + 1), "Lower in the order")]
                    .into_iter()
                    .enumerate()
            {
                let button =
                    Rect::from_min_size(pos2(row.right() - 92.0 + b as f32 * 46.0, row.top() + 2.0), vec2(44.0, 22.0));
                let Some(to) = to.filter(|to| *to < order.len()) else { continue };
                let button =
                    theme::button(ui, Id::unique(("letter order", letter, *owner, b)), button, label, false, theme);
                if button.on_hover_text(tip).clicked() {
                    actions.push(Action::OrderLetter { letter, owner: *owner, to });
                }
            }
            y += 30.0;
        }
        y += 22.0;
        text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, &format!("COLUMNS OF {letter}"), CAPS, theme.ink[2]);
        y += 14.0;
        if columns.is_empty() {
            let how = "None yet. The panel of a pattern has the letters as buttons.";
            theme::text_within(ui.painter(), at(16.0, y), Align2::LEFT_TOP, how, BODY, theme.ink[2], right - 16.0, 2);
            y += 34.0;
        }
        for pattern in &columns {
            let centre = y + 13.0;
            let open = Rect::from_min_size(at(right - 48.0, y + 1.0), vec2(48.0, 22.0));
            let cells = counted(pattern.letters.get(&letter).map_or(0, |cells| cells.len()), "cell");
            let cells = text(
                ui.painter(),
                pos2(open.left() - 8.0, origin.y + centre),
                Align2::RIGHT_CENTER,
                &cells,
                MONO,
                theme.ink[1],
            );
            let name = chip(ui, app, theme, at(16.0, centre), pattern.module);
            let room = cells.left() - name - 14.0;
            let named = doc.pattern_name(pattern);
            theme::text_within(
                ui.painter(),
                pos2(name + 8.0, origin.y + centre),
                Align2::LEFT_CENTER,
                &named,
                BODY,
                theme.ink[0],
                room,
                1,
            );
            let button = theme::button(ui, Id::unique(("open column", letter, pattern.id)), open, "Open", false, theme);
            if button.on_hover_text("Shows this pattern in the pattern editor, with the cursor in the column").clicked()
            {
                let place = pattern.letters.keys().position(|of| *of == letter).unwrap_or(0);
                let cursor = Cursor { row: 0, track: pattern.tracks.len() + place, part: 1 };
                actions.extend([Action::EditPattern(pattern.id), Action::SetCursor { cursor, select: false }]);
            }
            y += 28.0;
        }
        y += 22.0;
        text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, "NOW", CAPS, theme.ink[2]);
        y += 10.0;
        let playing = app.playing();
        let owner = app.letter_owner(letter).filter(|_| playing);
        let value = app.letter_now(letter).filter(|_| playing);
        let tracks = app.letter_tracks(letter);
        let rows = [
            (
                "Has the letter",
                match owner {
                    Some(owner) => app.name_of(owner),
                    None if playing => "no pattern that plays".into(),
                    None => "nothing plays".into(),
                },
            ),
            ("Its last cell", value.map_or("none yet".into(), |value| format!("{value:02X}"))),
            (
                "The song has",
                match tracks.len() {
                    0 if app.view.song_mode => "none of its settings".into(),
                    0 => "nothing in Pattern mode".into(),
                    n if n == of.moves.len() => "all its settings".into(),
                    n => format!("{n} of its {} settings", of.moves.len()),
                },
            ),
        ];
        for (name, says) in rows {
            text(ui.painter(), at(16.0, y + 12.0), Align2::LEFT_CENTER, name, BODY, theme.ink[2]);
            let (place, room) = (at(right, y + 12.0), right - 120.0);
            theme::text_within(ui.painter(), place, Align2::RIGHT_CENTER, &says, BODY, theme.ink[0], room, 1);
            y += 22.0;
        }
        if !also.is_empty() {
            y += 22.0;
            text(ui.painter(), at(16.0, y), Align2::LEFT_CENTER, "ALSO MOVED BY", CAPS, theme.ink[2]);
            y += 12.0;
            for line in &also {
                let says = format!("{line} The cell that is played last has it.");
                theme::text_within(
                    ui.painter(),
                    at(16.0, y),
                    Align2::LEFT_TOP,
                    &says,
                    BODY,
                    theme.ink[2],
                    right - 16.0,
                    2,
                );
                y += 36.0;
            }
        }
    });
}
