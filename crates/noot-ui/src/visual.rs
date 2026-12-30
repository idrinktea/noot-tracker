//! The pictures of the visualizer modules: the wave of a sound, its spectrum, its spectrum
//! over time, its two sides against each other, and two pictures to look at.

use crate::theme::{self, CAPS, MONO, Theme, Type, mix, text};
use egui::{
    Align2, Color32, ColorImage, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, TextureHandle, TextureOptions, Ui,
    Vec2, pos2, vec2,
};
use noot_app::visual::{self, Picture};
use noot_app::{App, note_name};
use noot_doc::Module;
use noot_dsp::db_to_gain;
use noot_module_api::picture::{self, oscilloscope, ridges, spectrogram, spectrum, stereo_scope, sunburst};
use std::f32::consts::{PI, TAU};

/// What is behind a picture that has colours of its own, in the light look too.
const NIGHT: Color32 = Color32::from_rgb(6, 7, 10);
/// How far under full level a ray of the sunburst and a line of the ridges reach, in dB.
const RAY_RANGE: f32 = 60.0;
const RIDGE_RANGE: f32 = 72.0;
/// How many frames of the newest sound are drawn round the inside of the sunburst.
const WAVE_ROUND: usize = 512;
/// How tall the two bars under a stereo scope are together.
const BARS: f32 = 36.0;
/// The most dots that a stereo scope draws.
const DOTS: usize = 1500;

/// The sets of colours, each from quiet to loud.
const FIRE: [[u8; 3]; 8] = [
    [0, 0, 4],
    [40, 11, 84],
    [101, 21, 110],
    [159, 42, 99],
    [212, 72, 66],
    [245, 125, 21],
    [250, 193, 39],
    [252, 255, 164],
];
const ICE: [[u8; 3]; 6] = [[0, 0, 8], [10, 25, 80], [20, 80, 160], [40, 160, 210], [140, 220, 240], [255, 255, 255]];
const RAINBOW: [[u8; 3]; 8] = [
    [0, 0, 0],
    [50, 0, 110],
    [20, 60, 210],
    [0, 170, 180],
    [50, 200, 70],
    [230, 220, 40],
    [245, 130, 20],
    [230, 40, 40],
];
const GREY: [[u8; 3]; 2] = [[0, 0, 0], [255, 255, 255]];

/// How large the box of a new module of this kind is on the floor.
pub fn new_size(kind: &str) -> Vec2 {
    match kind {
        visual::STEREO_SCOPE => vec2(220.0, 290.0),
        visual::SUNBURST => vec2(260.0, 300.0),
        visual::RIDGES => vec2(300.0, 250.0),
        visual::OSCILLOSCOPE => vec2(300.0, 200.0),
        _ => vec2(340.0, 220.0),
    }
}

/// The colour at a share of the way through a set of colours, from quiet to loud.
fn colour_of(set: f32, at: f32) -> Color32 {
    let stops: &[[u8; 3]] = match set.round() {
        picture::ICE => &ICE,
        picture::RAINBOW => &RAINBOW,
        picture::GREY => &GREY,
        _ => &FIRE,
    };
    let along = at.clamp(0.0, 1.0) * (stops.len() - 1) as f32;
    let under = (along as usize).min(stops.len() - 2);
    let part = |part: usize| {
        let (from, to) = (stops[under][part] as f32, stops[under + 1][part] as f32);
        (from + (to - from) * (along - under as f32)) as u8
    };
    Color32::from_rgb(part(0), part(1), part(2))
}

/// Small print on a picture. On a floor that is zoomed out it is drawn larger, so that it is
/// as large on the screen as in the full view. Smaller than that, a minus sign is lost.
fn label(painter: &Painter, pos: Pos2, anchor: Align2, name: &str, kind: Type, colour: Color32) {
    let zoom = painter.ctx().layer_transform_to_global(painter.layer_id()).map_or(1.0, |to| to.scaling);
    text(painter, pos, anchor, name, kind.size(kind.size / zoom.clamp(0.5, 1.0)), colour);
}

/// The area between a line and a floor under it, in one colour.
fn under(line: &[Pos2], floor: f32, colour: Color32) -> Shape {
    let mut area = Mesh::default();
    for point in line {
        area.colored_vertex(*point, colour);
        area.colored_vertex(pos2(point.x, floor), colour);
    }
    for i in 0..(line.len() as u32).saturating_sub(1) {
        area.add_triangle(2 * i, 2 * i + 1, 2 * i + 2);
        area.add_triangle(2 * i + 1, 2 * i + 3, 2 * i + 2);
    }
    Shape::mesh(area)
}

/// Draws the picture of a module whose sound is drawn, in `rect`.
pub fn show(ui: &Ui, app: &App, theme: &Theme, module: &Module, rect: Rect) {
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let colour = theme::colour(module.colour);
    let set = app.picture_settings(module);
    let nothing = Picture::default();
    let picture = app.picture(module.id).unwrap_or(&nothing);
    match module.kind.as_str() {
        visual::OSCILLOSCOPE => draw_wave(&painter, theme, picture, &set, rect, colour),
        visual::SPECTRUM => draw_spectrum(ui, &painter, theme, module, picture, &set, rect, colour),
        visual::SPECTROGRAM => draw_spectrogram(&painter, module, picture, &set, rect),
        visual::STEREO_SCOPE => draw_stereo(&painter, theme, picture, &set, rect, colour),
        visual::SUNBURST => draw_sunburst(&painter, picture, &set, rect),
        visual::RIDGES => draw_ridges(&painter, picture, &set, rect),
        _ => {}
    }
}

/// The oscilloscope: the wave of each side, or of both together, over the time it is set to.
fn draw_wave(painter: &Painter, theme: &Theme, picture: &Picture, set: &[f32], rect: Rect, colour: Color32) {
    theme::well(painter, rect, 6.0, theme.well, theme);
    let inner = rect.shrink(4.0);
    let each: [fn(&[f32; 2]) -> f32; 2] = [|[left, _]| *left, |[_, right]| *right];
    let sum: [fn(&[f32; 2]) -> f32; 1] = [|[left, right]| (left + right) / 2.0];
    let sides: &[fn(&[f32; 2]) -> f32] =
        if set[oscilloscope::SHOW].round() == oscilloscope::SUM { &sum } else { &each };
    let sound = &picture.sound;
    let shown = ((set[oscilloscope::TIME] / 1000.0 * picture.rate) as usize).max(2);
    let (trigger, level) = (set[oscilloscope::TRIGGER].round(), set[oscilloscope::TRIGGER_LEVEL]);
    let gain = db_to_gain(set[oscilloscope::ZOOM]);
    let mut clips = false;
    for (i, side) in sides.iter().enumerate() {
        let tall = inner.height() / sides.len() as f32;
        let lane = Rect::from_min_size(inner.min + vec2(0.0, i as f32 * tall), vec2(inner.width(), tall))
            .shrink2(vec2(0.0, 2.0));
        let y = |value: f32| lane.center().y - (value * gain).clamp(-1.0, 1.0) * lane.height() / 2.0;
        painter.hline(lane.x_range(), lane.center().y, Stroke::new(1.0, theme.line2));
        if trigger != oscilloscope::OFF {
            // The level that the wave goes through at the left edge.
            painter.hline(lane.x_range(), y(level), Stroke::new(1.0, mix(theme.accent, 0.6, theme.well)));
        }
        if sides.len() > 1 {
            label(painter, lane.left_top() + vec2(3.0, 1.0), Align2::LEFT_TOP, ["L", "R"][i], CAPS, theme.ink[2]);
        }
        // The picture waits until there is as much sound as it shows.
        if sound.len() < shown + 1 {
            continue;
        }
        let start = visual::trace_start(sound, shown, trigger, level, picture.rate);
        let first = start.ceil() as usize;
        let wave: Vec<f32> = sound[first..(first + shown).min(sound.len())].iter().map(side).collect();
        clips |= wave.iter().any(|value| value.abs() >= 1.0);
        let columns = lane.width().round().max(1.0) as usize;
        if wave.len() > 2 * columns {
            // More frames than the picture is wide: each column is as tall as the wave swings in it.
            let mut before = None;
            for (column, [low, high]) in visual::folded(&wave, columns).into_iter().enumerate() {
                let x = lane.left() + (column as f32 + 0.5) * lane.width() / columns as f32;
                // A column reaches to the column before it, so that the wave is one line.
                let [from, to] =
                    before.map_or([low, high], |[was_low, was_high]: [f32; 2]| [low.min(was_high), high.max(was_low)]);
                before = Some([low, high]);
                painter.vline(x, (y(to) - 0.5)..=(y(from) + 0.5), Stroke::new(1.0, colour));
            }
        } else {
            let x = |frame: usize| lane.left() + ((first + frame) as f32 - start) / shown as f32 * lane.width();
            let line = wave.iter().enumerate().map(|(frame, value)| pos2(x(frame), y(*value)));
            painter.line(line.collect(), Stroke::new(1.5, colour));
        }
    }
    let lasts = set[oscilloscope::TIME];
    let lasts = if lasts >= 1000.0 { format!("{:.2} s", lasts / 1000.0) } else { format!("{lasts:.1} ms") };
    label(painter, inner.right_bottom() + vec2(-3.0, -1.0), Align2::RIGHT_BOTTOM, &lasts, MONO.size(9.0), theme.ink[2]);
    if clips {
        label(painter, inner.right_top() + vec2(-3.0, 1.0), Align2::RIGHT_TOP, "CLIPS", CAPS, theme.rec);
    }
}

/// The spectrum: the level of each frequency, low at the left. Under the pointer it reads
/// the frequency, its note and its level.
#[allow(clippy::too_many_arguments)]
fn draw_spectrum(
    ui: &Ui,
    painter: &Painter,
    theme: &Theme,
    module: &Module,
    picture: &Picture,
    set: &[f32],
    rect: Rect,
    colour: Color32,
) {
    theme::well(painter, rect, 6.0, theme.well, theme);
    let inner = rect.shrink(4.0);
    let range = set[spectrum::RANGE];
    let x = |hz: f32| inner.left() + visual::place_of(hz) * inner.width();
    let y = |db: f32| inner.top() + (-db / range).clamp(0.0, 1.0) * inner.height();
    let faint = Stroke::new(1.0, theme.line2);
    for (hz, name) in [(100.0, "100"), (1000.0, "1k"), (10_000.0, "10k")] {
        painter.vline(x(hz), inner.y_range(), faint);
        label(
            painter,
            pos2(x(hz) + 3.0, inner.bottom() - 1.0),
            Align2::LEFT_BOTTOM,
            name,
            MONO.size(8.5),
            theme.ink[2],
        );
    }
    let step = if range > 70.0 { 30.0 } else { 20.0 };
    for line in 1..(range / step).ceil() as usize {
        let db = -(line as f32) * step;
        painter.hline(inner.x_range(), y(db), faint);
        let name = format!("{db:.0}");
        label(painter, pos2(inner.left() + 2.0, y(db) - 1.0), Align2::LEFT_BOTTOM, &name, MONO.size(8.5), theme.ink[2]);
    }
    let line = |levels: &[f32]| -> Vec<Pos2> {
        let across = |band: usize| inner.left() + (band as f32 + 0.5) / levels.len() as f32 * inner.width();
        levels.iter().enumerate().map(|(band, db)| pos2(across(band), y(*db))).collect()
    };
    if !picture.levels.is_empty() {
        let now = line(&picture.levels);
        painter.add(under(&now, inner.bottom(), colour.gamma_multiply(0.25)));
        painter.line(now, Stroke::new(1.5, colour));
    }
    if !picture.highest.is_empty() {
        painter.line(line(&picture.highest), Stroke::new(1.0, theme.ink[1]));
    }
    let over = ui.interact(inner, ui.scope_id().with(("spectrum", module.id)), Sense::hover());
    if let Some(at) = over.hover_pos().filter(|_| !picture.levels.is_empty()) {
        let share = ((at.x - inner.left()) / inner.width()).clamp(0.0, 1.0);
        let hz = visual::frequency_at(share);
        let band = ((share * picture.levels.len() as f32) as usize).min(picture.levels.len() - 1);
        let note = note_name((69.0 + 12.0 * (hz / 440.0).log2()).round() as i32);
        painter.vline(at.x, inner.y_range(), Stroke::new(1.0, theme.ink[2]));
        let reads = format!("{hz:.0} Hz  {note}  {:.1} dB", picture.levels[band]);
        label(painter, inner.right_top() + vec2(-3.0, 1.0), Align2::RIGHT_TOP, &reads, MONO.size(9.5), theme.ink[0]);
    }
}

/// The spectrogram: a column for each moment, the newest at the right, low frequencies at
/// the bottom, a loud frequency bright.
fn draw_spectrogram(painter: &Painter, module: &Module, picture: &Picture, set: &[f32], rect: Rect) {
    painter.rect_filled(rect, 6.0, NIGHT);
    let (range, colours) = (set[spectrogram::RANGE], set[spectrogram::COLOURS]);
    let (wide, tall) = (visual::LINES, visual::LINE_LEVELS);
    let mut dots = vec![colour_of(colours, 0.0); wide * tall];
    for (back, line) in picture.lines.iter().rev().take(wide).enumerate() {
        for (level, db) in line.iter().take(tall).enumerate() {
            dots[(tall - 1 - level) * wide + wide - 1 - back] = colour_of(colours, 1.0 + db / range);
        }
    }
    let image = ColorImage::new([wide, tall], dots);
    let ctx = painter.ctx();
    let id = egui::Id::unique(("spectrogram", module.id));
    let texture = match ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        Some(mut texture) => {
            texture.set(image, TextureOptions::LINEAR);
            texture
        }
        None => {
            let texture = ctx.load_texture("spectrogram", image, TextureOptions::LINEAR);
            ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
            texture
        }
    };
    let inner = rect.shrink(2.0);
    painter.image(texture.id(), inner, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    let ink = Color32::from_white_alpha(150);
    for (hz, name) in [(100.0, "100"), (1000.0, "1k"), (10_000.0, "10k")] {
        let y = inner.bottom() - visual::place_of(hz) * inner.height();
        painter.hline(inner.left()..=inner.left() + 5.0, y, Stroke::new(1.0, ink));
        label(painter, pos2(inner.left() + 8.0, y), Align2::LEFT_CENTER, name, MONO.size(8.5), ink);
    }
}

/// The stereo scope: a dot for each moment of the sound, and under them a bar for how alike
/// the two sides are and a bar for which side is louder.
fn draw_stereo(painter: &Painter, theme: &Theme, picture: &Picture, set: &[f32], rect: Rect, colour: Color32) {
    theme::well(painter, rect, 6.0, theme.well, theme);
    let inner = rect.shrink(4.0);
    let side = inner.width().min(inner.height() - BARS).max(0.0);
    let centre = pos2(inner.center().x, inner.top() + (inner.height() - BARS) / 2.0);
    let (scope, reach) = (Rect::from_center_size(centre, Vec2::splat(side)), side / 2.0);
    let turned = set[stereo_scope::SHOW].round() == stereo_scope::CENTRE_AND_SIDES;
    let faint = Stroke::new(1.0, theme.line2);
    let name = |at: Pos2, name: &str| label(painter, at, Align2::CENTER_CENTER, name, CAPS, theme.ink[2]);
    if turned {
        // A sound at full level on one side only is at the middle of an upper edge.
        let corners = [vec2(0.0, -reach), vec2(reach, 0.0), vec2(0.0, reach), vec2(-reach, 0.0)];
        painter.add(Shape::closed_line(corners.iter().map(|corner| centre + *corner).collect(), faint));
        painter.vline(centre.x, scope.y_range(), faint);
        for (across, side) in [(-1.0, "L"), (1.0, "R")] {
            let end = vec2(across * reach / 2.0, -reach / 2.0);
            painter.line_segment([centre - end, centre + end], faint);
            name(centre + end + vec2(across * 8.0, -8.0), side);
        }
    } else {
        painter.rect_stroke(scope, 0.0, faint, egui::StrokeKind::Inside);
        painter.vline(centre.x, scope.y_range(), faint);
        painter.hline(scope.x_range(), centre.y, faint);
        name(pos2(scope.right() - 7.0, centre.y - 8.0), "L");
        name(pos2(centre.x + 8.0, scope.top() + 8.0), "R");
    }
    let gain = db_to_gain(set[stereo_scope::ZOOM]);
    let sound = &picture.sound;
    let shown = ((set[stereo_scope::GLOW] / 1000.0 * picture.rate) as usize).min(sound.len());
    let mut dots = Mesh::default();
    for (i, frame) in sound[sound.len() - shown..].iter().enumerate().step_by((shown / DOTS).max(1)) {
        let [across, up] = visual::dot_of(*frame, turned);
        let at = centre + vec2(across, -up) * gain * reach;
        // The newest dot is the strongest.
        let strength = 0.15 + 0.85 * i as f32 / shown as f32;
        if scope.contains(at) {
            dots.add_colored_rect(Rect::from_center_size(at, Vec2::splat(1.6)), colour.gamma_multiply(strength));
        }
    }
    painter.add(Shape::mesh(dots));

    let recent = &sound[sound.len().saturating_sub((picture.rate / 2.0) as usize)..];
    let bar = |row: f32, ends: [&str; 2], value: f32, mark: Color32| {
        let line = Rect::from_min_size(
            pos2(inner.left(), inner.bottom() - BARS + 4.0 + row * 16.0),
            vec2(inner.width(), 14.0),
        );
        label(painter, line.left_center() + vec2(2.0, 0.0), Align2::LEFT_CENTER, ends[0], MONO.size(8.5), theme.ink[2]);
        label(
            painter,
            line.right_center() - vec2(2.0, 0.0),
            Align2::RIGHT_CENTER,
            ends[1],
            MONO.size(8.5),
            theme.ink[2],
        );
        let track = line.shrink2(vec2(20.0, 5.0));
        painter.rect_filled(track, 2.0, theme.well2);
        painter.vline(track.center().x, track.y_range().expand(2.0), Stroke::new(1.0, theme.ink[2]));
        let at = track.center().x + value.clamp(-1.0, 1.0) * track.width() / 2.0;
        painter.rect_filled(Rect::from_center_size(pos2(at, track.center().y), vec2(4.0, 10.0)), 1.5, mark);
    };
    let alike = visual::correlation(recent);
    bar(0.0, ["-1", "+1"], alike, if alike < 0.0 { theme.rec } else { colour });
    bar(1.0, ["L", "R"], visual::balance(recent), colour);
}

/// The sunburst: a ray for each band of frequencies, down both sides of a ring from its
/// top, and the newest sound as a wave round the inside of the ring.
fn draw_sunburst(painter: &Painter, picture: &Picture, set: &[f32], rect: Rect) {
    painter.rect_filled(rect, 6.0, NIGHT);
    let (centre, most) = (rect.center(), (rect.width().min(rect.height()) / 2.0 - 6.0).max(1.0));
    let ring = most * (0.24 + 0.14 * picture.pulse * set[sunburst::PULSE]);
    let colours = set[sunburst::COLOURS];
    let top = (picture.turned - 0.25) * TAU;
    let rays = picture.levels.len().max(1) as f32;
    let wide = (PI * ring / rays * 0.62).max(1.0);
    for (ray, level) in picture.levels.iter().enumerate() {
        let along = (ray as f32 + 0.5) / rays;
        let long = ((1.0 + level / RAY_RANGE).clamp(0.0, 1.0) * (most - ring)).max(1.0);
        let stroke = Stroke::new(wide, colour_of(colours, 0.3 + 0.7 * along));
        for side in [-1.0, 1.0] {
            let angle = top + side * along * PI;
            let out = vec2(angle.cos(), angle.sin());
            painter.line_segment([centre + out * ring, centre + out * (ring + long)], stroke);
        }
    }
    let newest = &picture.sound[picture.sound.len().saturating_sub(WAVE_ROUND)..];
    let round = newest.iter().enumerate().map(|(i, [left, right])| {
        let angle = top + i as f32 / newest.len() as f32 * TAU;
        let far = ring * (0.7 + 0.2 * ((left + right) / 2.0).clamp(-1.0, 1.0));
        centre + vec2(angle.cos(), angle.sin()) * far
    });
    painter.add(Shape::closed_line(round.collect(), Stroke::new(1.2, colour_of(colours, 0.85))));
}

/// The ridges: the lines one behind the other, the newest in front. A line hides what is
/// behind it.
fn draw_ridges(painter: &Painter, picture: &Picture, set: &[f32], rect: Rect) {
    painter.rect_filled(rect, 6.0, NIGHT);
    let inner = rect.shrink(8.0);
    let wave = set[ridges::SHOW].round() == ridges::WAVE;
    let tall = inner.height() * 0.4 * set[ridges::HEIGHT];
    let rows = (set[ridges::LINES].round() - 1.0).max(1.0);
    for (i, line) in picture.lines.iter().enumerate() {
        // 0 for the newest line, at the front, and 1 for the line at the back.
        let back = ((picture.lines.len() - 1 - i) as f32 / rows).min(1.0);
        let (wide, tall) = (inner.width() * (1.0 - 0.3 * back), tall * (1.0 - 0.3 * back));
        let base = inner.bottom() - if wave { tall / 2.0 } else { 0.0 } - back * inner.height() * 0.58;
        let left = inner.center().x - wide / 2.0;
        let high = |value: f32| match wave {
            true => value.clamp(-1.0, 1.0) / 2.0,
            false => (1.0 + value / RIDGE_RANGE).clamp(0.0, 1.0),
        };
        let across = |point: usize| left + point as f32 / (line.len() - 1).max(1) as f32 * wide;
        let points: Vec<Pos2> =
            line.iter().enumerate().map(|(point, value)| pos2(across(point), base - high(*value) * tall)).collect();
        painter.add(under(&points, base + if wave { tall / 2.0 } else { 0.0 } + 1.0, NIGHT));
        painter.line(points, Stroke::new(1.2, colour_of(set[ridges::COLOURS], 1.0 - 0.75 * back)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(colour: Color32) -> u32 {
        colour.r() as u32 + colour.g() as u32 + colour.b() as u32
    }

    #[test]
    fn each_set_of_colours_goes_from_dark_for_quiet_to_bright_for_loud() {
        for set in [picture::FIRE, picture::ICE, picture::RAINBOW, picture::GREY] {
            let (quiet, middle, loud) = (colour_of(set, 0.0), colour_of(set, 0.5), colour_of(set, 1.0));
            assert!(
                light(quiet) < 20 && light(middle) > 150 && light(loud) > 300,
                "{set}: {quiet:?} {middle:?} {loud:?}"
            );
        }
    }

    #[test]
    fn the_sets_of_colours_are_fire_ice_rainbow_and_grey() {
        let loud = |set: f32| colour_of(set, 1.0);
        assert_eq!(loud(picture::FIRE), Color32::from_rgb(252, 255, 164), "a pale yellow");
        assert_eq!(loud(picture::ICE), Color32::WHITE);
        assert_eq!(loud(picture::RAINBOW), Color32::from_rgb(230, 40, 40), "red");
        assert_eq!(colour_of(picture::GREY, 0.5), Color32::from_rgb(127, 127, 127));
        let ice = colour_of(picture::ICE, 0.5);
        assert!(ice.b() > ice.r() + 80, "ice is blue on the way: {ice:?}");
    }

    #[test]
    fn a_level_outside_the_range_of_a_picture_has_the_colour_of_its_end() {
        assert_eq!(colour_of(picture::FIRE, -2.0), colour_of(picture::FIRE, 0.0));
        assert_eq!(colour_of(picture::FIRE, 7.0), colour_of(picture::FIRE, 1.0));
    }
}
