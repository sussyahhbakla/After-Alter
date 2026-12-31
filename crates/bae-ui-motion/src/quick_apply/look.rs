//! How the windows of Quick Apply look: colors, letters, scroll bars and symbols, placed to the pixel as the
//! consoles animators know from After Effects have them. The symbols are our own drawings.

use bae_ui::theme::{self, Face};
use egui::{Color32, Id, Painter, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

const fn gray(v: u8) -> Color32 {
    Color32::from_rgb(v, v, v)
}

/// The colors of all the windows.
pub(crate) struct Look {
    /// The line around the console, and around the larger windows.
    pub edge: Color32,
    pub frame: Color32,
    /// The bar with the search field, and its end with the mark.
    pub bar: Color32,
    pub corner: Color32,
    /// Below the bar: alone, and with the list.
    pub under: Color32,
    pub under_list: [Color32; 2],
    /// Behind what is on the number keys, its letters, and the numbers below them.
    pub numbers: Color32,
    pub number: Color32,
    pub digit: Color32,
    /// The heads of the list, its rows, the chosen one.
    pub head: Color32,
    pub list: Color32,
    pub chosen: Color32,
    pub chosen_preset: Color32,
    pub track: Color32,
    pub thumb: Color32,
    pub grip: Color32,
    /// Letters: typed, not typed yet, small ones, a row's, on the chosen row.
    pub typed: Color32,
    pub hint: Color32,
    pub small: Color32,
    pub text: Color32,
    pub on: Color32,
    /// Symbols: as they are, pointed at, with nothing to do.
    pub icon: Color32,
    pub icon_on: Color32,
    pub icon_off: Color32,
    /// The settings: the window, wells, buttons and Cancel, what goes around OK, heads of tables,
    /// the lines between columns there and below, and beside the buttons.
    pub window: Color32,
    pub well: Color32,
    pub button: Color32,
    pub cancel: Color32,
    pub ok: Color32,
    pub table: Color32,
    pub line_head: Color32,
    pub line: Color32,
    pub line_between: Color32,
    /// Labels, a button's letters, the arrow of a menu, the version, the signs of a row.
    pub label: Color32,
    pub value: Color32,
    pub arrow: Color32,
    pub version: Color32,
    pub remove: Color32,
    pub empty: Color32,
    /// A mark in a box, and what is not marked.
    pub check: Color32,
    pub unmarked: [Color32; 2],
    /// A small window: its title and the letters of that (the system's, dark in both), its field.
    pub title: Color32,
    pub titled: Color32,
    pub field: [Color32; 2],
    /// The gallery: its bar, behind everything, behind the list, behind the picture, the handle
    /// between, around the button of the list; letters, and those beside the name.
    pub gallery_bar: Color32,
    pub gallery: Color32,
    pub pictures: Color32,
    pub pane: Color32,
    pub handle: Color32,
    pub swap: Color32,
    pub word: Color32,
    pub about: Color32,
}

const BLUE: Color32 = Color32::from_rgb(0x00, 0x71, 0xbc);

pub(crate) const DARK: Look = Look {
    edge: gray(0xcb),
    frame: gray(0x4c),
    bar: gray(0x18),
    corner: gray(0x10),
    under: gray(0x0b),
    under_list: [gray(0x2b), gray(0x2e)],
    numbers: gray(0x0d),
    number: Color32::from_rgb(0x00, 0x78, 0xc4),
    digit: gray(0x4d),
    head: gray(0x29),
    list: gray(0x1e),
    chosen: BLUE,
    chosen_preset: Color32::from_rgb(0xc0, 0x17, 0x15),
    track: gray(0x25),
    thumb: gray(0x71),
    grip: gray(0x4a),
    typed: gray(0xde),
    hint: gray(0x48),
    small: gray(0x7d),
    text: gray(0xc8),
    on: gray(0xff),
    icon: gray(0xca),
    icon_on: gray(0xff),
    icon_off: gray(0x68),
    window: gray(0x26),
    well: gray(0x18),
    button: gray(0x1b),
    cancel: gray(0x20),
    ok: BLUE,
    table: gray(0x21),
    line_head: gray(0x38),
    line: Color32::from_rgba_premultiplied(0x10, 0x10, 0x10, 0x35),
    line_between: gray(0x3a),
    label: gray(0xdb),
    value: gray(0xa4),
    arrow: gray(0xd4),
    version: gray(0x4b),
    remove: gray(0x64),
    empty: gray(0x4a),
    check: Color32::from_rgb(0x00, 0x88, 0xc0),
    unmarked: [gray(0x16), gray(0x60)],
    title: gray(0x34),
    titled: gray(0xb0),
    field: [gray(0x1b), gray(0x18)],
    gallery_bar: gray(0x20),
    gallery: gray(0x14),
    pictures: gray(0x18),
    pane: gray(0x19),
    handle: gray(0x82),
    swap: gray(0x13),
    word: gray(0xc8),
    about: gray(0x87),
};

/// The same in light colors.
pub(crate) const LIGHT: Look = Look {
    edge: gray(0x34),
    frame: gray(0xb3),
    bar: gray(0xe7),
    corner: gray(0xef),
    under: gray(0xf3),
    under_list: [gray(0xd2), gray(0xcf)],
    numbers: gray(0xf2),
    number: Color32::from_rgb(0x00, 0x78, 0xc4),
    digit: gray(0xb3),
    head: gray(0xd6),
    list: gray(0xe1),
    chosen: BLUE,
    chosen_preset: Color32::from_rgb(0xc0, 0x17, 0x15),
    track: gray(0xda),
    thumb: gray(0x8e),
    grip: gray(0xb4),
    typed: gray(0x00),
    hint: gray(0x73),
    small: gray(0x91),
    text: gray(0x4f),
    on: gray(0xff),
    icon: gray(0x35),
    icon_on: gray(0x00),
    icon_off: gray(0x9c),
    window: gray(0xd9),
    well: gray(0xe4),
    button: gray(0xe4),
    cancel: gray(0xdf),
    ok: gray(0xcc),
    table: gray(0xde),
    line_head: gray(0xbe),
    line: Color32::from_rgba_premultiplied(0x21, 0x21, 0x21, 0x35),
    line_between: gray(0xbb),
    label: gray(0x24),
    value: gray(0x5b),
    arrow: gray(0x2b),
    version: gray(0xb3),
    remove: gray(0x9f),
    empty: gray(0xb6),
    check: Color32::from_rgb(0x00, 0x88, 0xc0),
    unmarked: [gray(0xea), gray(0x9f)],
    title: gray(0x34),
    titled: gray(0xb0),
    field: [gray(0xe4), gray(0xe7)],
    gallery_bar: gray(0xdf),
    gallery: gray(0xd5),
    pictures: gray(0xd9),
    pane: gray(0xe6),
    handle: gray(0xc0),
    swap: gray(0xec),
    word: gray(0x3c),
    about: gray(0x78),
};

impl Look {
    pub fn of(light: bool) -> &'static Look {
        if light { &LIGHT } else { &DARK }
    }
}

/// The dot before the effects, the presets, the commands.
pub(crate) const DOTS: [Color32; 3] = [
    Color32::from_rgb(0x00, 0x71, 0xbc),
    Color32::from_rgb(0xb8, 0x16, 0x16),
    Color32::from_rgb(0x3c, 0x9a, 0x3c),
];

/// Letters of `size` from `x` on, standing on `baseline`; where they end. No wider than `width`:
/// the end is cut off with three dots.
pub(crate) fn letters(
    p: &Painter,
    x: f32,
    baseline: f32,
    text: &str,
    size: f32,
    color: Color32,
    width: f32,
) -> f32 {
    let font = theme::face(p.ctx(), Face::Arial, size);
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let galley = p.layout_job(job);
    let at = pos2(x, baseline - theme::baseline_offset(&galley));
    let end = x + galley.size().x;
    p.galley(at, galley, color);
    end
}

/// Letters with their middle at `x`.
pub(crate) fn centered(
    p: &Painter,
    x: f32,
    baseline: f32,
    text: &str,
    font: (Face, f32),
    color: Color32,
) {
    let font = theme::face(p.ctx(), font.0, font.1);
    let galley = p.layout_no_wrap(text.to_owned(), font, color);
    let x = x - galley.size().x / 2.0;
    let at = pos2(x, baseline - theme::baseline_offset(&galley));
    p.galley(at, galley, color);
}

/// The scroll bar in `track` of a list `full` high of which `shown` is seen, `offset` of it above.
pub(crate) fn scroll_bar(
    ui: &Ui,
    id: Id,
    track: Rect,
    [full, shown]: [f32; 2],
    offset: &mut f32,
    look: &Look,
) {
    let p = ui.painter();
    p.rect_filled(track, 0.0, look.track);
    let most = (full - shown).max(1.0);
    let height = (track.height() * shown / full).max(24.0).round();
    let free = (track.height() - height).max(1.0);
    let drag = ui.interact(track, id, Sense::click_and_drag());
    if drag.dragged() {
        *offset += drag.drag_delta().y * most / free;
    } else if let Some(at) = drag.interact_pointer_pos().filter(|_| drag.clicked()) {
        *offset = (at.y - track.top() - height / 2.0) * most / free;
    }
    let y = track.top() + (offset.clamp(0.0, most) / most * free).round();
    let thumb = Rect::from_min_size(pos2(track.left(), y), vec2(track.width(), height));
    p.rect_filled(thumb, 0.0, look.thumb);
    for i in 0..3 {
        let y = thumb.center().y.floor() - 4.0 + i as f32 * 3.0;
        let line = Rect::from_x_y_ranges(thumb.x_range().shrink(4.0), y..=y + 2.0);
        p.rect_filled(line, 0.0, look.grip);
    }
}

/// The symbols. Each is drawn into the rectangle it takes on a console.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Symbol {
    Search,
    Camera,
    Gallery,
    Save,
    Settings,
    Mark,
    Export,
    Delete,
    Copy,
    Whole,
    Part,
    Close,
    Swap,
    Enlarge,
    Reduce,
    Remove,
    Empty,
}

pub(crate) fn symbol(p: &Painter, which: Symbol, r: Rect, color: Color32, behind: Color32) {
    let (w, h) = (r.width(), r.height());
    let at = |x: f32, y: f32| pos2(r.left() + x * w, r.top() + y * h);
    let line = |width: f32| Stroke::new(width, color);
    let fill = |points: Vec<Pos2>| egui::Shape::convex_polygon(points, color, Stroke::NONE);
    // (A circle's line is drawn around it.)
    let ring = |middle: Pos2, radius: f32, line: Stroke| {
        p.circle_stroke(middle, radius - line.width / 2.0, line);
    };
    match which {
        Symbol::Search => {
            let radius = w * 0.31;
            let middle = r.min + Vec2::splat(radius + 1.5);
            ring(middle, radius, line(w * 0.13));
            let out = middle + Vec2::splat(radius * std::f32::consts::FRAC_1_SQRT_2 + 0.5);
            p.line_segment([out, r.max - Vec2::splat(1.0)], line(w * 0.135));
        }
        Symbol::Camera => {
            let body = Rect::from_min_max(at(0.0, 0.18), r.max);
            p.rect_filled(body, 1.0, color);
            p.rect_filled(Rect::from_min_max(at(0.26, 0.0), at(0.74, 0.3)), 1.0, color);
            ring(at(0.5, 0.55), w * 0.2, Stroke::new(1.9, behind));
            p.rect_filled(
                Rect::from_center_size(at(0.87, 0.32), vec2(3.0, 2.0)),
                0.0,
                behind,
            );
        }
        Symbol::Gallery => {
            for i in 0..3 {
                let top = r.top() + i as f32 * (h + 1.0) / 3.0;
                let small = vec2(w * 0.23, (h - 2.0) / 3.0);
                p.rect_filled(Rect::from_min_size(pos2(r.left(), top), small), 0.0, color);
            }
            p.rect_filled(Rect::from_min_max(at(0.31, 0.0), r.max), 0.0, color);
            let hills = [
                (0.41, 0.64),
                (0.41, 0.54),
                (0.50, 0.34),
                (0.60, 0.46),
                (0.74, 0.28),
                (0.88, 0.54),
                (0.88, 0.64),
            ];
            let hills = hills.map(|(x, y)| at(x, y)).to_vec();
            let hills = egui::epaint::PathShape {
                points: hills,
                closed: true,
                fill: behind,
                stroke: egui::epaint::PathStroke::NONE,
            };
            p.add(hills);
        }
        Symbol::Save => {
            // (Its small triangle says there is a menu.)
            let tray = Rect::from_min_max(at(0.0, 0.0), pos2(r.left() + 14.0, r.top() + 16.0));
            let (x, foot) = (tray.center().x, tray.bottom() - 1.0);
            p.line_segment([pos2(x, tray.top()), pos2(x, foot - 5.0)], line(1.8));
            let tip = pos2(x, foot - 2.6);
            p.add(fill(vec![
                tip,
                tip + vec2(-3.4, -3.6),
                tip + vec2(3.4, -3.6),
            ]));
            let side = foot - 2.4;
            let points = [
                pos2(tray.left() + 0.9, side),
                pos2(tray.left() + 0.9, foot),
                pos2(tray.right() - 0.9, foot),
                pos2(tray.right() - 0.9, side),
            ];
            p.line(points.to_vec(), line(1.8));
            let end = r.max;
            let corner = vec![end, end - vec2(4.0, 0.0), end - vec2(0.0, 4.0)];
            let dim = color.gamma_multiply(0.45);
            p.add(egui::Shape::convex_polygon(corner, dim, Stroke::NONE));
        }
        Symbol::Settings => {
            let (middle, outer) = (r.center(), h / 2.0);
            for i in 0..6 {
                let way = Vec2::angled(
                    std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 3.0,
                );
                let side = way.rot90() * outer * 0.28;
                let (foot, top) = (middle + way * outer * 0.5, middle + way * outer);
                p.add(fill(vec![
                    foot + side,
                    top + side * 0.7,
                    top - side * 0.7,
                    foot - side,
                ]));
            }
            p.circle_filled(middle, outer * 0.7, color);
            p.circle_filled(middle, outer * 0.32, behind);
        }
        Symbol::Mark => {
            // BAE's own: a curve between two keyframes.
            let (from, to) = (at(0.12, 0.88), at(0.88, 0.12));
            let bend = [from, pos2(to.x, from.y), pos2(from.x, to.y), to];
            let curve = egui::epaint::CubicBezierShape::from_points_stroke(
                bend,
                false,
                Color32::TRANSPARENT,
                line(2.4),
            );
            p.add(curve);
            p.circle_filled(from, 2.4, color);
            p.circle_filled(to, 2.4, color);
        }
        Symbol::Export => {
            let y = r.center().y;
            p.line_segment([pos2(r.left(), y), pos2(r.right() - 4.0, y)], line(1.2));
            let tip = pos2(r.right() - 2.5, y);
            p.add(fill(vec![
                tip,
                tip + vec2(-3.5, -3.0),
                tip + vec2(-3.5, 3.0),
            ]));
            p.line_segment([r.right_top(), r.right_bottom()], line(1.2));
        }
        Symbol::Delete | Symbol::Close => {
            let r = r.shrink(1.0);
            p.line_segment([r.left_top(), r.right_bottom()], line(1.5));
            p.line_segment([r.left_bottom(), r.right_top()], line(1.5));
        }
        Symbol::Whole => {
            p.rect_stroke(r, 0.0, line(1.0), StrokeKind::Inside);
            p.hline(r.x_range(), r.top() + 1.0, line(2.0));
        }
        Symbol::Part => {
            let front = r.with_min_y(r.top() + 3.0).with_max_x(r.right() - 3.0);
            let back = front.translate(vec2(3.0, -3.0));
            for at in [back, front] {
                p.rect_filled(at, 0.0, behind);
                p.rect_stroke(at, 0.0, line(1.0), StrokeKind::Inside);
                p.hline(at.x_range(), at.top() + 1.0, line(2.0));
            }
        }
        Symbol::Copy => {
            let front = r.with_min_x(r.left() + 2.5).with_min_y(r.top() + 2.5);
            p.rect_stroke(front, 0.5, line(1.3), StrokeKind::Inside);
            let (x, y) = (r.left() + 0.6, r.top() + 0.6);
            let back = [
                pos2(r.right() - 2.5, y),
                pos2(x, y),
                pos2(x, r.bottom() - 2.5),
            ];
            p.line(back.to_vec(), line(1.3));
        }
        Symbol::Enlarge | Symbol::Reduce => {
            let radius = w * 0.34;
            let middle = r.min + Vec2::splat(radius + 1.0);
            ring(middle, radius, line(1.8));
            let out = middle + Vec2::splat(radius * std::f32::consts::FRAC_1_SQRT_2);
            p.line_segment([out, r.max - Vec2::splat(1.0)], line(2.0));
            p.hline(middle.x - 2.5..=middle.x + 2.5, middle.y, line(1.0));
            if which == Symbol::Enlarge {
                p.vline(middle.x, middle.y - 2.5..=middle.y + 2.5, line(1.0));
            }
        }
        Symbol::Remove => {
            // A bin with a cross.
            p.rect_filled(Rect::from_min_max(at(0.3, 0.0), at(0.7, 0.1)), 0.0, color);
            p.rect_filled(Rect::from_min_max(at(0.0, 0.07), at(1.0, 0.17)), 0.0, color);
            let body = Rect::from_min_max(at(0.09, 0.21), at(0.95, 0.97));
            p.rect_filled(body, 1.0, color);
            let cross = Rect::from_center_size(body.center(), Vec2::splat(4.0));
            let line = Stroke::new(1.2, behind);
            p.line_segment([cross.left_top(), cross.right_bottom()], line);
            p.line_segment([cross.left_bottom(), cross.right_top()], line);
        }
        Symbol::Empty => {
            ring(r.center(), w / 2.0 - 0.7, line(1.4));
            p.hline(
                r.center().x - 4.0..=r.center().x + 4.0,
                r.center().y,
                line(1.4),
            );
        }
        Symbol::Swap => {
            for (y, way) in [(0.27, -1.0), (0.73, 1.0)] {
                let y = r.top() + y * h;
                p.hline(r.x_range(), y, line(1.6));
                let tip = pos2(r.center().x + way * w / 2.0, y);
                let back = way * -3.6;
                p.add(fill(vec![
                    tip,
                    tip + vec2(back, -3.4),
                    tip + vec2(back, 3.4),
                ]));
            }
        }
    }
}
