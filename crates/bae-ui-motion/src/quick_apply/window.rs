//! The console: a bar with the search field and four buttons, beside the pointer, and below it what
//! was found. Every measure is one of FX Console 1.0.7's, in points.

use bae_ui::native_menu::{self, Item};
use bae_ui::theme::Face;
use bae_ui::{Accessible as _, Chord, Invocation, dialog, tr};
use egui::{Event, Id, ImeEvent, Key, Modifiers, Order, Rect, Sense, Ui, Vec2, pos2, vec2};
use serde_json::json;

use super::look::{DOTS, Look, Symbol, centered, letters, scroll_bar, symbol};
use super::{CONSOLE, Kept, Kind, Open, Settings, To};
use crate::frames;

/// How wide it is, and without the search field.
const WIDE: f32 = 397.0;
const NARROW: f32 = 218.0;
/// The bar with its lines.
const BAR: f32 = 45.0;
const NOTE: f32 = 22.0;
/// The end of the bar with the mark.
const CORNER: f32 = 45.0;
pub(super) const HEAD: f32 = 20.0;
const ROW: f32 = 30.0;
/// The most the list takes.
const LIST: f32 = 231.0;
const TRACK: f32 = 18.0;
/// What is on the number keys, below the bar while nothing is typed, and how wide each is.
const NUMBER_ROW: f32 = 34.0;
const NUMBER: f32 = 44.0;
const SELECTED: egui::Color32 = egui::Color32::from_rgb(0x33, 0x99, 0xff);
/// The rows Page Up and Page Down go.
const PAGE: i32 = 7;

pub(super) enum Done {
    Closed,
    /// The chosen entry is used.
    Run(To),
    /// What is on this number is.
    Number(usize),
    /// Something else is done; whether it stays open.
    Ask(Invocation, bool),
    Settings,
    /// The chosen entry becomes a favorite, or is none any more.
    Favorite,
    Blacklist,
    /// It goes on this number.
    Shortcut(usize),
}

fn id() -> Id {
    Id::new("bae-ui-motion.quick-apply")
}

/// What the keys of this pass ask for. They are taken before the search field sees them, and done
/// after it has taken the letters typed before them.
#[derive(Default)]
pub(super) struct Keys {
    pub steps: i32,
    pub tab: bool,
    pub done: Option<Done>,
}

/// `held`: the Enter that opened the window is still down. `by`: the keys that close it as well.
/// `numbers`: they are keys, no letters.
pub(super) fn keys(ui: &Ui, held: &mut bool, by: &[Chord], numbers: bool) -> Keys {
    let mut keys = Keys::default();
    let new = bae_ui::keymap::presses(ui.ctx());
    let again = |key: &Key, repeat: bool| new.as_ref().map_or(repeat, |new| !new.contains(key));
    ui.input_mut(|i| {
        *held &= i.key_down(Key::Enter);
        i.events.retain(|event| {
            // (A number comes as a letter, too; with an input method on, as what it has composed.)
            if let Event::Text(text) | Event::Ime(ImeEvent::Commit(text)) = event
                && numbers
                && let Some(n) = number(text)
            {
                keys.done = Some(Done::Number(n));
                return false;
            }
            let Event::Key {
                key,
                physical_key,
                pressed: true,
                repeat,
                modifiers,
            } = event
            else {
                return true;
            };
            // (Held down they come again and again.)
            if by
                .iter()
                .any(|c| c.matches(*key, *physical_key, *modifiers))
            {
                if !again(key, *repeat) {
                    keys.done = Some(Done::Closed);
                }
                return false;
            }
            match key {
                Key::ArrowDown => keys.steps += 1,
                Key::ArrowUp => keys.steps -= 1,
                Key::PageDown => keys.steps += PAGE,
                Key::PageUp => keys.steps -= PAGE,
                Key::Tab => keys.tab = true,
                Key::Escape => keys.done = Some(Done::Closed),
                Key::Enter if again(key, *repeat) || *held => {}
                Key::Enter => keys.done = Some(Done::Run(target(*modifiers))),
                Key::Space if modifiers.command || modifiers.ctrl => {}
                _ => return true,
            }
            false
        });
    });
    keys
}

/// Which of the number keys `text` is; a Chinese input method can have it write the wide ones.
fn number(text: &str) -> Option<usize> {
    let mut letters = text.chars();
    let first = letters.next().filter(|_| letters.next().is_none())?;
    let n = match first {
        '\u{ff11}'..='\u{ff19}' => u32::from(first) - 0xff11,
        _ => first.to_digit(10)?.checked_sub(1)?,
    };
    usize::try_from(n).ok()
}

/// Where what is applied goes with `modifiers` held (AE's Quick Apply).
fn target(modifiers: Modifiers) -> To {
    match (modifiers.command, modifiers.alt) {
        (true, true) => To::Adjustment,
        (true, false) => To::NewLayer,
        _ => To::Selected,
    }
}

/// How high the list is with everything in it.
pub(super) fn list_height(open: &Open) -> f32 {
    open.heads().len() as f32 * HEAD + open.hits.len() as f32 * ROW
}

fn size(open: &Open) -> Vec2 {
    if !open.searches() {
        return vec2(NARROW, BAR + NOTE + 1.0);
    }
    let below = match (open.text.trim().is_empty(), open.hits.is_empty()) {
        (true, _) if open.numbers => NUMBER_ROW,
        (true, _) => return vec2(WIDE, BAR),
        (_, true) => HEAD,
        _ => list_height(open).min(LIST - 1.0),
    };
    vec2(WIDE, BAR + below + 1.0)
}

/// Draws it; `Some` when something is to be done.
pub(super) fn show(ctx: &egui::Context, open: &mut Open, kept: &Kept) -> Option<Done> {
    let look = Look::of(kept.settings.light);
    let screen = ctx.content_rect();
    let first = open.at.is_none();
    open.fresh = first;
    let size = size(open);
    // It stands on the pointer.
    let at = *open.at.get_or_insert_with(|| {
        let pointer = ctx.input(|i| i.pointer.latest_pos());
        pointer.unwrap_or(screen.center()) - vec2(size.x / 2.0, size.y)
    });
    // (Inside the window, the list too when it comes.)
    let least = screen.min.max(at.min(screen.max - size));
    let at = pos2(least.x.round(), least.y.round());
    dialog::block_background(ctx, id());
    let mut done = None;
    let area = egui::Area::new(id())
        .order(Order::Foreground)
        .fade_in(false)
        .constrain(false)
        .fixed_pos(at)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (rect, _) = ui.allocate_exact_size(size, Sense::click_and_drag());
            done = contents(ui, rect, open, kept, look);
        });
    if first {
        ctx.move_to_top(area.response.layer_id);
    }
    // Dismissal raises the blocker. Raising both on the next opening
    // preserves their relative order, so keep the bar above it every pass.
    ctx.set_sublayer(dialog::blocker_layer(id()), area.response.layer_id);
    // A click beside it closes it.
    let beside = ctx.input(|i| {
        let there = Rect::from_min_size(at, size);
        i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !there.contains(p))
    });
    match beside && !egui::Popup::is_any_open(ctx) {
        true => Some(Done::Closed),
        false => done,
    }
}

fn contents(ui: &mut Ui, rect: Rect, open: &mut Open, kept: &Kept, look: &Look) -> Option<Done> {
    let searches = open.searches();
    // (Without a layer there is nothing they could go on.)
    let numbers = searches && open.text.is_empty();
    // (What goes down now is not what opened it.)
    let new = bae_ui::keymap::presses(ui.ctx()).unwrap_or_default();
    open.held &= open.fresh || !new.contains(&Key::Enter);
    let mut keys = match egui::Popup::is_any_open(ui.ctx()) {
        true => Keys::default(),
        // (In the first pass it can still be the press that opened it.)
        false if open.fresh => keys(ui, &mut open.held, &[], numbers),
        false => keys(ui, &mut open.held, &open.by, numbers),
    };
    let p = ui.painter().clone();
    p.rect_filled(rect, 0.0, look.bar);
    let (left, top, right) = (rect.left(), rect.top(), rect.right());
    let inside = rect.shrink(1.0);
    let line = |y: f32, color| {
        let line = Rect::from_min_max(
            pos2(inside.left(), top + y),
            pos2(inside.right(), top + y + 1.0),
        );
        p.rect_filled(line, 0.0, color);
    };
    let corner = Rect::from_min_max(
        pos2(right - CORNER, top + 1.0),
        pos2(right - 1.0, top + 43.0),
    );
    p.rect_filled(corner, 0.0, look.corner);

    if searches {
        let glass = Rect::from_min_size(pos2(left + 14.0, top + 12.0), Vec2::splat(23.0));
        symbol(&p, Symbol::Search, glass, look.icon_on, look.bar);
        let field = Rect::from_min_max(
            pos2(left + 55.0, top + 3.0),
            pos2(right - 217.0, top + 40.0),
        );
        let name = tr(CONSOLE);
        if search_field(ui, field, "Fx", name, 20.0, &mut open.text, look) {
            open.find(kept);
        }
    }
    if let Some(asked) = buttons(ui, rect, open.comp, look) {
        keys.done = Some(asked);
    }
    if keys.steps != 0 {
        open.step(keys.steps);
    }
    if keys.tab {
        open.next_kind();
    }

    let list = Rect::from_min_max(pos2(inside.left(), top + BAR), inside.max);
    // (What is written in place of the list, for who hears it.)
    let note = |text: &str| {
        let area = ui.interact(list, id().with("note"), Sense::hover());
        let _ = area.labeled(egui::WidgetType::Label, text);
    };
    if !searches {
        line(43.0, look.under);
        line(44.0, look.under_list[0]);
        p.rect_filled(list, 0.0, look.head);
        let text = tr("No layer is selected.");
        let baseline = list.top() + 11.0;
        letters(&p, left + 15.0, baseline, text, 10.0, look.small, NARROW);
        note(text);
    } else if open.text.trim().is_empty() {
        line(43.0, look.under);
        if open.numbers {
            line(44.0, look.under_list[0]);
            p.rect_filled(list, 0.0, look.numbers);
            if let Some(n) = numbers_row(ui, list, &kept.settings, look) {
                keys.done = Some(Done::Number(n));
            }
        }
    } else {
        line(43.0, look.under_list[0]);
        line(44.0, look.under_list[1]);
        if open.hits.is_empty() {
            p.rect_filled(list, 0.0, look.head);
            let baseline = list.top() + 12.0;
            let text = tr("No Matches");
            letters(&p, left + 35.0, baseline, text, 10.0, look.small, WIDE);
            note(text);
        } else if let Some(asked) = rows(ui, list, open, Some(&kept.settings), look) {
            keys.done = Some(asked);
        }
    }
    let edge = egui::Stroke::new(1.0, look.edge);
    p.rect_stroke(rect, 0.0, edge, egui::StrokeKind::Inside);
    keys.done
}

fn field_id() -> Id {
    id().with("search")
}

/// Chooses all of `text`, which the field begins with.
pub(super) fn select_all(ctx: &egui::Context, text: &str) {
    let end = egui::text::CCursor::new(text.chars().count());
    let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), end);
    let mut state = egui::text_edit::TextEditState::default();
    state.cursor.set_char_range(Some(all));
    state.store(ctx, field_id());
}

/// The field that has the keyboard all the time, with `hint` while it is empty; whether its text
/// changed.
pub(super) fn search_field(
    ui: &mut Ui,
    rect: Rect,
    hint: &str,
    name: &str,
    size: f32,
    text: &mut String,
    look: &Look,
) -> bool {
    let field = field_id();
    // (Only when it has it not: to be asked for the focus ends what an input method composes.)
    if !egui::Popup::is_any_open(ui.ctx()) && !ui.memory(|m| m.has_focus(field)) {
        ui.memory_mut(|m| m.request_focus(field));
    }
    let font = bae_ui::theme::face(ui.ctx(), Face::Arial, size);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    let visuals = child.visuals_mut();
    visuals.text_cursor.stroke = egui::Stroke::new(2.0, look.thumb);
    visuals.selection.bg_fill = SELECTED;
    visuals.selection.stroke.color = look.typed;
    // (What the hint is drawn in, whatever color it has of its own.)
    visuals.weak_text_color = Some(look.hint);
    // (Compared: what an input method shows while it composes is looked for as well.)
    let before = text.clone();
    let edit = egui::TextEdit::singleline(text)
        .id(field)
        .font(font.clone())
        .hint_text(egui::RichText::new(hint).font(font))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .desired_width(rect.width())
        .vertical_align(egui::Align::Center)
        .min_size(vec2(0.0, rect.height()))
        .text_color(look.typed);
    let response = child.add(edit);
    let changed = *text != before;
    let _ = response.labeled_value(egui::WidgetType::TextEdit, name, text);
    // The arrows, Tab and Esc are the console's, not egui's way from widget to widget.
    let filter = egui::EventFilter {
        tab: true,
        horizontal_arrows: true,
        vertical_arrows: true,
        escape: true,
    };
    ui.memory_mut(|m| m.set_focus_lock_filter(field, filter));
    changed
}

/// The camera, the gallery, the arrow with its menu, the settings and the mark.
fn buttons(ui: &Ui, rect: Rect, comp: bool, look: &Look) -> Option<Done> {
    let mut done = None;
    let top = rect.top();
    // Where each symbol is, from the right end.
    let button = |which: Symbol, back: f32, y: f32, size: [f32; 2], on: bool, name: &str| {
        let sign = Rect::from_min_size(pos2(rect.right() - back, top + y), size.into());
        let area = Rect::from_center_size(
            pos2(sign.center().x, top + BAR / 2.0),
            vec2(43.0, BAR - 2.0),
        );
        let sense = if on { Sense::click() } else { Sense::hover() };
        let response = ui
            .interact(area, id().with(name), sense)
            .labeled(egui::WidgetType::Button, name);
        let ink = match (on, response.hovered()) {
            (false, _) => look.icon_off,
            (_, true) => look.icon_on,
            _ => look.icon,
        };
        symbol(ui.painter(), which, sign, ink, look.bar);
        response.on_hover_text(name)
    };
    let keep = tr(frames::KEEP_TITLE);
    if button(Symbol::Camera, 205.0, 14.0, [20.0, 16.0], comp, keep).clicked() {
        done = Some(Done::Ask(Invocation::new(frames::KEEP), true));
    }
    let gallery = tr(frames::GALLERY);
    if button(Symbol::Gallery, 160.0, 15.0, [17.0, 14.0], true, gallery).clicked() {
        done = Some(Done::Ask(Invocation::new(frames::OPEN), false));
    }
    let save = tr("Save Picture...");
    let arrow = button(Symbol::Save, 116.0, 14.0, [19.0, 20.0], comp, save);
    if comp {
        let items = || -> Vec<Item> {
            let items = frames::KINDS.iter();
            let items = items.map(|(label, to)| Item::tagged(tr(label), true, *to));
            items.collect()
        };
        if let Some(path) = native_menu::below(&arrow, id().with("save"), items) {
            let to = frames::KINDS[path[0]].1;
            let ask = Invocation::with_params(frames::KEEP, json!({"to": to}));
            done = Some(Done::Ask(ask, false));
        }
    }
    let settings = tr("Settings");
    if button(Symbol::Settings, 75.0, 13.0, [18.0, 18.0], true, settings).clicked() {
        done = Some(Done::Settings);
    }
    let mark = Rect::from_min_size(pos2(rect.right() - 33.0, top + 11.0), vec2(20.0, 22.0));
    symbol(
        ui.painter(),
        Symbol::Mark,
        mark,
        bae_ui::theme::color::ACCENT,
        look.corner,
    );
    done
}

/// What the number keys apply; the one that is clicked.
fn numbers_row(ui: &Ui, row: Rect, settings: &Settings, look: &Look) -> Option<usize> {
    let mut clicked = None;
    for (n, shortcut) in settings.shortcuts.iter().enumerate() {
        let Some(shortcut) = shortcut else {
            continue;
        };
        let at = pos2(row.left() + n as f32 * NUMBER, row.top());
        let cell = Rect::from_min_size(at, vec2(NUMBER, row.height()));
        let name = &shortcut.item.name;
        let response = ui
            .interact(cell, id().with(("number", n)), Sense::click())
            .labeled(egui::WidgetType::Button, name);
        let p = ui.painter().with_clip_rect(cell);
        let ink = if response.hovered() {
            look.icon_on
        } else {
            look.number
        };
        let middle = cell.center().x + 0.3;
        centered(
            &p,
            middle,
            row.top() + 19.0,
            &shortcut.label,
            (Face::Trebuchet, 14.0),
            ink,
        );
        let digit = (n + 1).to_string();
        centered(
            &p,
            middle,
            row.top() + 29.0,
            &digit,
            (Face::Trebuchet, 10.0),
            look.digit,
        );
        let line = pos2(cell.right() - 2.0, row.top() + 6.0);
        p.rect_filled(Rect::from_min_size(line, vec2(2.0, 22.0)), 0.0, look.list);
        if response.clicked() {
            clicked = Some(n);
        }
    }
    clicked
}

/// Where `row` begins, from the top of the whole list.
pub(super) fn row_top(open: &Open, row: usize) -> f32 {
    top(&open.heads(), row)
}

fn top(heads: &[(usize, Kind)], row: usize) -> f32 {
    let before = heads.iter().filter(|(at, _)| *at <= row).count();
    row as f32 * ROW + before as f32 * HEAD
}

/// What was found; something when it is used with the mouse. With `settings` a row has a menu.
pub(super) fn rows(
    ui: &Ui,
    list: Rect,
    open: &mut Open,
    settings: Option<&Settings>,
    look: &Look,
) -> Option<Done> {
    let p = ui.painter().with_clip_rect(list);
    let full = list_height(open);
    let more = full > list.height() + 1.0;
    let most = (full - list.height()).max(0.0);
    // (In a small window the bar is beside the list.)
    let beside = settings.is_none();
    let width = list.width() - if more && !beside { TRACK } else { 0.0 };
    p.rect_filled(list, 0.0, look.list);
    let heads = open.heads();
    let top_of = |row: usize| top(&heads, row);

    if std::mem::take(&mut open.reveal) {
        let top = top_of(open.chosen);
        // (The head comes along with the first row under it.)
        let first = heads.iter().any(|(at, _)| *at == open.chosen);
        let from = top - if first { HEAD } else { 0.0 };
        open.offset = open
            .offset
            .clamp((top + ROW - list.height()).min(from), from);
    }
    let over = ui.rect_contains_pointer(list);
    if over {
        open.offset -= ui.input(|i| i.smooth_scroll_delta().y);
    }
    if more {
        let track = match beside {
            true => Rect::from_min_size(list.right_top(), vec2(TRACK - 2.0, list.height())),
            false => Rect::from_min_max(
                pos2(list.right() + 1.0 - TRACK, list.top() + 1.0),
                list.max - vec2(1.0, 1.0),
            ),
        };
        let sizes = [full, list.height()];
        scroll_bar(
            ui,
            id().with("scroll"),
            track,
            sizes,
            &mut open.offset,
            look,
        );
    }
    open.offset = open.offset.clamp(0.0, most).round();

    let mut done = None;
    let (left, top) = (list.left(), list.top() - open.offset);
    for (i, (row, kind)) in heads.iter().enumerate() {
        let y = top + *row as f32 * ROW + i as f32 * HEAD;
        let head = Rect::from_min_size(pos2(left, y), vec2(width, HEAD));
        if !head.intersects(list) {
            continue;
        }
        p.rect_filled(head, 0.0, look.head);
        p.circle_filled(pos2(left + 22.0, y + 10.0), 3.0, DOTS[*kind as usize]);
        let name = tr(match kind {
            Kind::Effect => "Effects",
            Kind::Preset => "Presets",
            Kind::Command => "Commands",
        });
        letters(&p, left + 34.75, y + 12.0, name, 10.0, look.small, width);
    }
    let moved = ui.input(|i| i.pointer.delta() != Vec2::ZERO);
    for row in 0..open.hits.len() {
        let y = top + top_of(row);
        let at = Rect::from_min_size(pos2(left, y), vec2(width, ROW));
        if !at.intersects(list) {
            continue;
        }
        let entry = &open.entries[open.hits[row]];
        let response = ui
            .interact(at.intersect(list), id().with(("row", row)), Sense::click())
            .labeled_toggle(
                egui::WidgetType::SelectableLabel,
                &entry.title,
                row == open.chosen,
            );
        // The pointer chooses where it moves, and a click uses it.
        if (response.hovered() && moved) || response.secondary_clicked() {
            open.chosen = row;
        }
        if response.clicked() {
            open.chosen = row;
            done = Some(Done::Run(target(ui.input(|i| i.modifiers))));
        }
        let on = row == open.chosen;
        if on {
            let fill = match entry.kind() {
                Kind::Preset => look.chosen_preset,
                _ => look.chosen,
            };
            p.rect_filled(at, 0.0, fill);
        }
        let ink = if on { look.on } else { look.text };
        letters(
            &p,
            left + 43.0,
            y + 18.0,
            &entry.title,
            14.0,
            ink,
            width - 48.0,
        );
        if let Some(settings) = settings.filter(|_| entry.kind() != Kind::Command) {
            let favorite = settings.favorites.iter().any(|f| f.item.key == entry.key);
            let items = || row_menu(&entry.title, favorite, settings);
            if let Some(path) = native_menu::context(&response, items) {
                done = in_row_menu(&path, settings).or(done);
            }
        }
    }
    done
}

/// The menu of a row.
fn row_menu(title: &str, favorite: bool, settings: &Settings) -> Vec<Item> {
    let line = |label: &str, on: bool| Item::tagged(tr(label), on, "");
    let favorite = match favorite {
        true => "Remove from Favorites",
        false => "Add to Favorites",
    };
    let taken = settings.shortcuts.iter().flatten();
    let taken: Vec<Item> = (taken.map(|s| Item::tagged(s.item.name.as_str(), true, ""))).collect();
    vec![
        Item::info(title),
        Item::Separator,
        line(favorite, true),
        line("Create Shortcut", taken.len() < settings.shortcuts.len()),
        Item::Submenu {
            label: tr("Replace Shortcut").to_owned(),
            enabled: !taken.is_empty(),
            items: taken,
        },
        line("Blacklist", true),
    ]
}

/// What the line at `path` of [`row_menu`] does.
fn in_row_menu(path: &[usize], settings: &Settings) -> Option<Done> {
    let mut numbers = settings.shortcuts.iter();
    match path {
        [2] => Some(Done::Favorite),
        [3] => numbers.position(Option::is_none).map(Done::Shortcut),
        [4, i] => {
            let mut taken = numbers.enumerate().filter(|(_, s)| s.is_some());
            taken.nth(*i).map(|(n, _)| Done::Shortcut(n))
        }
        [5] => Some(Done::Blacklist),
        _ => None,
    }
}
