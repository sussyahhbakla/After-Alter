//! The small windows over the settings: another name of a favorite, what the button of a number
//! says, what goes on a number or is applied in place of a favorite, and the console's own key.

use bae_ui::keymap::take_pressed;
use bae_ui::theme::Face;
use bae_ui::{Chord, tr};
use egui::{Align2, Color32, CornerRadius, Key, Order, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

use super::super::look::{Look, Symbol, centered, letters, symbol};
use super::super::{CONSOLE, Kept, Shortcut, short, window};
use super::{Button, Open, Page, id};

const WIDE: f32 = 300.0;
const TITLE: f32 = 33.0;
/// Where the list begins, the most it takes, and what is below it.
const LIST: [f32; 3] = [77.0, 300.0, 10.0];
/// The round corners a window has here.
const ROUND: u8 = if cfg!(target_os = "macos") { 12 } else { 8 };
/// The keys that are held, as each system calls them, where each has its box, and the plus after.
const HELD: &[(&str, f32, f32)] = match cfg!(target_os = "macos") {
    true => &[
        ("CTRL", 10.0, 67.25),
        ("OPT", 85.0, 139.25),
        ("SHIFT", 160.0, 221.0),
        ("CMD", 240.0, 0.0),
    ],
    false => &[
        ("CTRL", 10.0, 67.25),
        ("ALT", 85.0, 139.25),
        ("SHIFT", 160.0, 0.0),
    ],
};

pub(super) enum Small {
    /// Another name of this favorite.
    Alias(usize, String),
    /// What the button of this number says.
    Label(usize, String),
    /// What goes on this number.
    Shortcut(usize),
    /// What is applied in place of this favorite.
    Override(usize),
    /// The console's key; `set`: more than what is held with it.
    Key { chord: Chord, set: bool },
}

impl Small {
    /// Asks for another key than `now`.
    pub fn key(now: Option<Chord>) -> Self {
        let chord = now.unwrap_or(Chord::key(Key::Space));
        Small::Key { chord, set: false }
    }
}

/// Which of [`HELD`] is on.
fn held(chord: &mut Chord, i: usize) -> &mut bool {
    match (i, cfg!(target_os = "macos")) {
        (0, true) => &mut chord.mac_ctrl,
        (0, false) | (3, _) => &mut chord.command,
        (1, _) => &mut chord.alt,
        _ => &mut chord.shift,
    }
}

/// What a pass ends with.
enum End {
    Stays,
    Closed,
    /// What is in it counts.
    Done,
}

/// Draws the one that is open.
pub(super) fn show(ctx: &egui::Context, open: &mut Open, look: &Look) {
    let Some(mut small) = open.small.take() else {
        return;
    };
    let list = match open.search.text.trim().is_empty() {
        true => 0.0,
        false => window::list_height(&open.search).min(LIST[1]),
    };
    // (How far each is below the top of the settings.)
    let (down, height) = match &small {
        Small::Alias(..) => (86.0, 107.0),
        Small::Label(..) => (83.0, 117.0),
        Small::Shortcut(_) | Small::Override(_) if list == 0.0 => (91.0, 87.0),
        Small::Shortcut(_) | Small::Override(_) => (91.0, LIST[0] + list + LIST[2]),
        Small::Key { .. } => (214.0, 172.0),
    };
    let screen = ctx.content_rect();
    let size = vec2(WIDE, height);
    let settings = open.at.unwrap_or(screen.min).max(screen.min);
    let at = settings + vec2((super::SIZE.x - WIDE) / 2.0, down) + open.small_moved;
    let at = at.min(screen.max - size).max(screen.min).round();
    let me = id().with("small");
    bae_ui::dialog::block_background(ctx, me);
    let first = std::mem::take(&mut open.small_new);
    let mut end = End::Stays;
    let area = egui::Area::new(me)
        .order(Order::Foreground)
        .fade_in(false)
        .constrain(false)
        .fixed_pos(at)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (rect, drag) = ui.allocate_exact_size(size, Sense::click_and_drag());
            if drag.dragged() {
                open.small_moved += drag.drag_delta();
            }
            let page = Page {
                p: ui.painter().clone(),
                at: rect.min,
                look,
            };
            end = frame(ui, &page, rect, &title(&small, open));
            let more = match &mut small {
                Small::Alias(_, text) => typed(ui, &page, "Alias", text, 77.0, first),
                Small::Label(_, text) => typed(ui, &page, "Label", text, 87.0, first),
                Small::Key { chord, set } => key(ui, &page, chord, set),
                _ => found(ui, &page, open, list),
            };
            if !matches!(more, End::Stays) {
                end = more;
            }
        });
    if first {
        ctx.move_to_top(area.response.layer_id);
    }
    match end {
        End::Stays => open.small = Some(small),
        End::Closed => {}
        End::Done => done(small, open),
    }
}

fn title(small: &Small, open: &Open) -> String {
    match small {
        Small::Alias(..) => tr("Add Alias").to_owned(),
        Small::Label(n, _) => {
            let on = open.settings.shortcuts[*n].as_ref();
            tr("Set Label for {name}").replace("{name}", on.map_or("", |s| &s.item.name))
        }
        Small::Shortcut(_) => tr("Set Shortcut").to_owned(),
        Small::Override(_) => tr("Set Override").to_owned(),
        Small::Key { .. } => tr("Custom Shortcut Key").to_owned(),
    }
}

/// Takes over what `small` is for.
fn done(small: Small, open: &mut Open) {
    let item = open.search.chosen().map(super::Entry::item);
    let settings = &mut open.settings;
    match (small, item) {
        (Small::Alias(i, text), _) => settings.favorites[i].alias = text.trim().to_owned(),
        (Small::Label(n, text), _) => {
            if let Some(shortcut) = &mut settings.shortcuts[n] {
                shortcut.label = text.trim().to_owned();
            }
        }
        (Small::Shortcut(n), Some(item)) => {
            let label = short(&item.name);
            settings.shortcuts[n] = Some(Shortcut { item, label });
        }
        (Small::Override(i), Some(item)) => settings.favorites[i].instead = Some(item),
        (Small::Key { chord, .. }, _) => open.key = Some(chord),
        _ => {}
    }
}

/// The window with its title, as a window of the system's in dark colors; its button closes it.
fn frame(ui: &Ui, page: &Page<'_>, rect: Rect, title: &str) -> End {
    let look = page.look;
    let p = &page.p;
    p.rect_filled(rect, ROUND, look.window);
    let bar = rect.with_max_y(rect.top() + TITLE);
    let top = CornerRadius {
        nw: ROUND,
        ne: ROUND,
        sw: 0,
        se: 0,
    };
    p.rect_filled(bar, top, look.title);
    let mac = cfg!(target_os = "macos");
    let x = if mac { 84.0 } else { 12.0 };
    let font = bae_ui::theme::bold(ui.ctx(), 13.0).unwrap_or(bae_ui::theme::font(13.0));
    let format = egui::TextFormat {
        // (As the system sets a title.)
        extra_letter_spacing: if mac { 0.7 } else { 0.0 },
        ..egui::TextFormat::simple(font, look.titled)
    };
    let title = egui::text::LayoutJob::single_section(title.to_owned(), format);
    let title = p.layout_job(title);
    let at = Align2::LEFT_CENTER.anchor_size(rect.min + vec2(x, 16.0), title.size());
    p.galley(at.min, title, look.titled);
    let middle = match mac {
        true => rect.min + vec2(16.0, 16.0),
        false => pos2(rect.right() - 20.0, bar.center().y),
    };
    let button = Rect::from_center_size(middle, Vec2::splat(if mac { 14.0 } else { 10.0 }));
    let close = ui.interact(button.expand(4.0), id().with("small-close"), Sense::click());
    let close = bae_ui::Accessible::labeled(close, egui::WidgetType::Button, tr("Close"));
    if mac {
        p.circle_filled(middle, 7.0, Color32::from_rgb(0xf4, 0x54, 0x4a));
        for i in 1..3 {
            p.circle_filled(
                middle + vec2(i as f32 * 23.0, 0.0),
                7.0,
                Color32::from_gray(0x56),
            );
        }
        if close.hovered() {
            let cross = Rect::from_center_size(middle, Vec2::splat(6.0));
            symbol(
                p,
                Symbol::Close,
                cross,
                Color32::from_black_alpha(0xa0),
                look.title,
            );
        }
    } else {
        let ink = if close.hovered() {
            Color32::WHITE
        } else {
            look.titled
        };
        symbol(p, Symbol::Close, button, ink, look.title);
    }
    if close.clicked() {
        End::Closed
    } else {
        End::Stays
    }
}

/// Enter and Esc, before the field sees them.
fn enter_or_esc(ui: &Ui) -> End {
    ui.input_mut(|i| {
        let none = egui::Modifiers::NONE;
        match (
            i.consume_key(none, Key::Escape),
            i.consume_key(none, Key::Enter),
        ) {
            (true, _) => End::Closed,
            (_, true) => End::Done,
            _ => End::Stays,
        }
    })
}

/// OK and Cancel at `y`, `wide` each.
fn ok(ui: &Ui, page: &Page<'_>, y: f32, wide: f32, kind: Button, end: &mut End) {
    if page.button(ui, [10.0, y, wide, 20.0], tr("OK"), kind) {
        *end = End::Done;
    }
    if page.button(
        ui,
        [290.0 - wide, y, wide, 20.0],
        tr("Cancel"),
        Button::Plain,
    ) {
        *end = End::Closed;
    }
}

/// A field with `hint` in it, and its buttons at `y`.
fn typed(ui: &mut Ui, page: &Page<'_>, hint: &str, text: &mut String, y: f32, first: bool) -> End {
    let mut end = enter_or_esc(ui);
    let [fill, around] = page.look.field;
    let field = page.rect([10.0, 42.0, 280.0, 25.0]);
    let line = Stroke::new(1.0, around);
    page.p
        .rect(field, 0.0, fill, line, egui::StrokeKind::Inside);
    if first {
        window::select_all(ui.ctx(), text);
    }
    let field = page.rect([14.0, 42.0, 272.0, 23.0]);
    window::search_field(ui, field, tr(hint), tr(hint), 15.0, text, page.look);
    ok(ui, page, y, 130.0, Button::Plain, &mut end);
    end
}

/// The field of the console and the list below it, `height` high.
fn found(ui: &mut Ui, page: &Page<'_>, open: &mut Open, height: f32) -> End {
    let look = page.look;
    let keys = window::keys(ui, &mut false, &[], false);
    let field = page.rect([9.0, 41.0, 282.0, 27.0]);
    let line = Stroke::new(1.0, look.value);
    page.p
        .rect(field, 0.0, look.field[0], line, egui::StrokeKind::Inside);
    let glass = page.rect([13.0, 45.0, 18.0, 18.0]);
    symbol(&page.p, Symbol::Search, glass, look.icon_on, look.field[0]);
    let field = page.rect([44.0, 41.0, 244.0, 25.0]);
    let search = &mut open.search;
    let name = tr(CONSOLE);
    if window::search_field(ui, field, "Fx", name, 15.0, &mut search.text, look) {
        let settings = open.settings.clone();
        search.find(&Kept {
            settings,
            ..Default::default()
        });
    }
    if keys.steps != 0 {
        search.step(keys.steps);
    }
    if keys.tab {
        search.next_kind();
    }
    let mut done = keys.done;
    if height > 0.0 && !search.hits.is_empty() {
        let list = page.rect([10.0, LIST[0], 264.0, height]);
        done = window::rows(ui, list, search, None, look).or(done);
    }
    match done {
        Some(window::Done::Run(_)) if search.chosen().is_some() => End::Done,
        Some(window::Done::Closed) => End::Closed,
        _ => End::Stays,
    }
}

/// The boxes for what is held, and the key that was pressed.
fn key(ui: &Ui, page: &Page<'_>, chord: &mut Chord, set: &mut bool) -> End {
    let look = page.look;
    let mut end = End::Stays;
    match ui.input_mut(take_pressed) {
        None => {}
        Some(pressed) if pressed == Chord::key(Key::Escape) => end = End::Closed,
        Some(pressed) if pressed == Chord::key(Key::Enter) && *set => end = End::Done,
        Some(pressed) => {
            // (What is held with it is held as well as what is marked.)
            let marked = *chord;
            *chord = pressed;
            for i in 0..HELD.len() {
                *held(chord, i) |= *held(&mut marked.clone(), i);
            }
            *set = true;
        }
    }
    let mut shown = String::new();
    for (i, (name, x, plus)) in HELD.iter().enumerate() {
        let on = held(chord, i);
        if page.check(ui, *x, 45.0, name, *on) {
            *on = !*on;
        }
        let at = page.at + vec2(*x, 54.0);
        letters(
            &page.p,
            at.x + 20.0,
            at.y,
            name,
            12.0,
            look.label,
            f32::INFINITY,
        );
        if *plus > 0.0 {
            let x = page.at.x + plus;
            letters(&page.p, x, at.y, "+", 12.0, look.label, f32::INFINITY);
        }
        if *on {
            shown.push_str(name);
            shown.push_str(" + ");
        }
    }
    let name = match *set {
        true => Chord::key(chord.key).display(),
        false => String::new(),
    };
    shown.push_str(&name);
    page.fill([10.0, 67.0, 280.0, 35.0], look.numbers);
    let at = page.at + vec2(WIDE / 2.0, 88.0);
    centered(
        &page.p,
        at.x,
        at.y,
        shown.trim_end(),
        (Face::Arial, 16.0),
        look.value,
    );
    let note = tr("Note: Some shortcuts may be taken already.");
    let at = page.at + vec2(11.0, 124.0);
    letters(&page.p, at.x, at.y, note, 12.0, look.value, 280.0);
    let kind = if *set { Button::Main } else { Button::Off };
    ok(ui, page, 142.0, 135.0, kind, &mut end);
    end
}
