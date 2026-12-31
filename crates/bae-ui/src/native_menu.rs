//! Menus that do not fit in a floating panel window open as system menus.
//!
//! A floating panel in its own OS window can be small; a context menu or a
//! list dropdown drawn by egui stays inside that window and is cut off at its
//! edge. AE's floating panels use the system's menus, which overlap the
//! window, keep on screen and close on a click elsewhere by themselves. So an
//! open popup in such a window that would not fit ([`instead_of_popup`])
//! describes its lines ([`Item`]) instead of drawing them; the shell shows
//! them as a system menu after the frame ([`take_request`]) and hands the
//! choice back ([`deliver`]); the popup's own code then runs the chosen line
//! as a click would. A popup that fits, and every popup of the main window,
//! is drawn as before; only the windows with the system's menus wherever they
//! are ([`menu`]) have them in the main window, too.
//!
//! X11 has no menus for a program to show: the shell shows BAE's own there, in
//! windows that lie over the others ([`crate::menu_bar::windows`]).

use std::time::{Duration, Instant};

use egui::{Context, Id, Pos2, Rect, Response, Ui, Vec2, ViewportId, emath::TSTransform, vec2};

use crate::action::Invocation;

/// One line of a menu shown by the system.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    /// A line that runs something when chosen.
    Action {
        label: String,
        enabled: bool,
        /// A check mark (`Some(true)`) or room for one (`Some(false)`).
        checked: Option<bool>,
        /// The command it runs: the shell shows its keyboard shortcut.
        invocation: Option<Invocation>,
        /// What the popup's code knows the line by (a list index, a title).
        tag: Option<String>,
    },
    Separator,
    Submenu {
        label: String,
        enabled: bool,
        items: Vec<Item>,
    },
}

impl Item {
    /// A line running `invocation`.
    pub fn command(label: impl Into<String>, enabled: bool, invocation: Invocation) -> Self {
        Item::Action {
            label: label.into(),
            enabled,
            checked: None,
            invocation: Some(invocation),
            tag: None,
        }
    }

    /// A line the popup's code runs itself, known by `tag`.
    pub fn tagged(label: impl Into<String>, enabled: bool, tag: impl Into<String>) -> Self {
        Item::Action {
            label: label.into(),
            enabled,
            checked: None,
            invocation: None,
            tag: Some(tag.into()),
        }
    }

    /// A greyed line that only tells something (AE's About… lines).
    pub fn info(label: impl Into<String>) -> Self {
        Item::Action {
            label: label.into(),
            enabled: false,
            checked: None,
            invocation: None,
            tag: None,
        }
    }

    /// The same line with a check mark (`true`) or room for one.
    pub fn checked(mut self, on: bool) -> Self {
        if let Item::Action { checked, .. } = &mut self {
            *checked = Some(on);
        }
        self
    }

    fn label(&self) -> &str {
        match self {
            Item::Action { label, .. } | Item::Submenu { label, .. } => label,
            Item::Separator => "",
        }
    }
}

/// One line of a menu as the user sees it: its title, whether it can be
/// chosen and its check mark (`None`: none). For comparing a system menu's
/// lines ([`top_lines`]) with the drawn ones (`testing::drawn_menu_lines`).
#[derive(Clone, Debug, PartialEq)]
pub struct MenuLine {
    pub label: String,
    pub enabled: bool,
    pub checked: Option<bool>,
}

/// The lines of `items` at their own level (separators left out, a submenu
/// as its title).
pub fn top_lines(items: &[Item]) -> Vec<MenuLine> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Action {
                label,
                enabled,
                checked,
                ..
            } => Some(MenuLine {
                label: label.clone(),
                enabled: *enabled,
                checked: *checked,
            }),
            Item::Submenu { label, enabled, .. } => Some(MenuLine {
                label: label.clone(),
                enabled: *enabled,
                checked: None,
            }),
            Item::Separator => None,
        })
        .collect()
}

/// A list dropdown's lines: `items` (`None`: a separator), the `selected` one
/// checked, those not `enabled` greyed; each line's tag is its index.
pub fn list<S: AsRef<str>>(
    items: &[Option<S>],
    selected: Option<usize>,
    enabled: impl Fn(usize) -> bool,
) -> Vec<Item> {
    items
        .iter()
        .enumerate()
        .map(|(i, item)| match item {
            Some(label) => {
                let item = Item::tagged(label.as_ref(), enabled(i), i.to_string());
                item.checked(selected == Some(i))
            }
            None => Item::Separator,
        })
        .collect()
}

/// What the shell shows: `items` at `at` (points of `viewport`'s window).
#[derive(Clone, Debug)]
pub struct Request {
    pub owner: Id,
    pub viewport: ViewportId,
    pub at: Pos2,
    /// The button whose list it is: `at` is its lower left corner.
    pub button: Option<Rect>,
    pub items: Vec<Item>,
}

/// The line chosen in a system menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    /// Its place: the index in the menu, then in each submenu.
    pub path: Vec<usize>,
    pub invocation: Option<Invocation>,
    pub tag: Option<String>,
}

/// What an open popup does this frame ([`instead_of_popup`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Draw it as usual.
    Draw,
    /// Its system menu is open: draw nothing (the popup is off screen).
    Waiting,
    /// Run this line, as if clicked, and close the popup.
    Chosen(Chosen),
    /// Closed without a choice: close the popup.
    Dismissed,
}

#[derive(Clone, Debug)]
enum State {
    Waiting {
        items: Vec<Item>,
        since: Instant,
        viewport: ViewportId,
        /// The pass of `viewport` in which its popup was last there.
        asked: u64,
    },
    /// Handed back when the menu closed: `at` then, and the passes `viewport`
    /// had completed by then.
    Chosen {
        chosen: Chosen,
        at: Instant,
        pass: u64,
    },
    Dismissed {
        at: Instant,
        pass: u64,
    },
}

/// A choice or dismissal its popup did not take this soon after the menu
/// closed is stale: the popup closed meanwhile (its window closed, say), so
/// opening it again starts afresh. Wall-clock time (no frame runs while the
/// menu is open) and passes of its window (it takes it in the very next).
const STALE_CHOICE: Duration = Duration::from_secs(2);
const STALE_PASSES: u64 = 3;
/// A request the shell never answered (no window to show it in).
const STALE_WAIT: Duration = Duration::from_secs(600);
/// Room kept between a popup and its window's edges.
const EDGE: f32 = 4.0;

fn requests_id() -> Id {
    Id::new("bae.native_menu.requests")
}

fn state_id(owner: Id) -> Id {
    Id::new("bae.native_menu.state").with(owner)
}

/// Whether this pass draws a floating panel window that is an OS window of
/// its own (not the main window, nor a floating window drawn inside it).
pub fn in_os_window(ctx: &Context) -> bool {
    !ctx.embed_viewports() && ctx.viewport_id() != ViewportId::ROOT
}

/// Whether something `size` points big fits in this pass's window.
pub fn fits(ctx: &Context, size: Vec2) -> bool {
    let room = room(ctx);
    size.x <= room.x && size.y <= room.y
}

/// Space for a popup, in logical points in the current viewport.
pub fn room(ctx: &Context) -> Vec2 {
    ctx.content_rect().size() - vec2(2.0 * EDGE, 2.0 * EDGE)
}

/// The same height limit for context menus, submenus and dropdowns.
/// egui shrinks the scroll area to its contents for a short menu.
pub fn scroll_within_window<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let max = (room(ui.ctx()).y - ui.spacing().menu_margin.sum().y).max(40.0);
    egui::ScrollArea::vertical()
        .max_height(max)
        // An area starts at 400 points even in a tall window. Let the menu
        // use the window height before auto-shrinking to its actual rows.
        .min_scrolled_height(max)
        .show(ui, add)
        .inner
}

/// Keep the popup and scroll area code shared across menu call sites.
pub fn show_popup(popup: egui::Popup<'_>, add: &mut dyn FnMut(&mut Ui)) {
    popup.show(|ui| scroll_within_window(ui, add));
}

/// A scrollable context menu at the pointer.
pub fn context_menu(resp: &Response, add: &mut dyn FnMut(&mut Ui)) {
    show_popup(popup_at_pointer(resp), add);
}

/// The popup of a context menu. Another right click on `resp` opens it at the new place, as every
/// system has it: egui alone would close it, with the click that asks for it.
pub(crate) fn popup_at_pointer(resp: &Response) -> egui::Popup<'_> {
    let popup = egui::Popup::context_menu(resp);
    if !resp.secondary_clicked() {
        return popup;
    }
    let asked = (popup.get_id(), resp.ctx.cumulative_pass_nr());
    resp.ctx.data_mut(|d| d.insert_temp(asked_id(), asked));
    popup.close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
}

/// The popup that the last right click asked for, and the pass of that.
fn asked_id() -> Id {
    Id::new("bae.native_menu.asked")
}

/// About how big `items` are drawn as an egui menu in `ui`'s style.
pub fn menu_size(ui: &Ui, items: &[Item]) -> Vec2 {
    let spacing = ui.spacing();
    let row = spacing.interact_size.y + spacing.item_spacing.y;
    let line = 2.0 * spacing.item_spacing.y + 1.0;
    // A submenu opens on its own: the biggest level is what must fit.
    let sub = items
        .iter()
        .filter_map(|i| match i {
            Item::Submenu { items, .. } => Some(menu_size(ui, items)),
            _ => None,
        })
        .fold(Vec2::ZERO, |a, b| a.max(b));
    let font = egui::TextStyle::Button.resolve(ui.style());
    let widest = items
        .iter()
        .map(|i| {
            ui.painter()
                .layout_no_wrap(i.label().to_owned(), font.clone(), egui::Color32::WHITE)
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    let height: f32 = items
        .iter()
        .map(|i| match i {
            Item::Separator => line,
            _ => row,
        })
        .sum();
    let margin = spacing.menu_margin.sum();
    // Room for a check mark before the label and an arrow after it.
    (vec2(widest + 48.0, height) + margin).max(sub)
}

/// In an open popup's contents: when this is a floating panel's OS window
/// and `items` (built only then) do not fit in it, they are shown as a
/// system menu at `at` instead, the popup kept open off screen until the
/// menu closes; `owner` names the popup (stable while it is open). The
/// caller draws the popup on [`Outcome::Draw`], nothing on
/// [`Outcome::Waiting`], and closes it on the other two.
pub fn instead_of_popup(
    ui: &mut Ui,
    owner: Id,
    at: Pos2,
    items: impl FnOnce() -> Vec<Item>,
) -> Outcome {
    // (Where the shell has no system menus the popup is drawn all the same, and scrolls.)
    if !in_os_window(ui.ctx()) || shown_where(ui.ctx()).is_none() {
        return Outcome::Draw;
    }
    unless(ui, owner, at, items, items_fit)
}

fn items_fit(ui: &Ui, items: &[Item]) -> bool {
    fits(ui.ctx(), menu_size(ui, items)) && !hangs_over(ui.ctx())
}

/// Whether a part of this floating window is beside its screen, where nobody sees what is drawn.
/// Only on X11, where the windows of menus are BAE's own; the other systems stay as they are.
fn hangs_over(ctx: &Context) -> bool {
    let window = ctx.input(|i| i.viewport().inner_rect);
    let window = window.filter(|_| shown_where(ctx) == Some(Where::InFloatingWindows));
    window.is_some_and(|window| {
        let screen = crate::dock::screen_at(ctx, window.center());
        // (Half a point is lost by rounding at a scale of 150 %.)
        screen.is_some_and(|screen| !screen.expand(0.5).contains_rect(window))
    })
}

/// Shows `items` as a system menu unless they are `drawn`.
fn unless(
    ui: &Ui,
    owner: Id,
    at: Pos2,
    items: impl FnOnce() -> Vec<Item>,
    drawn: impl FnOnce(&Ui, &[Item]) -> bool,
) -> Outcome {
    let ctx = ui.ctx().clone();
    let now = Instant::now();
    let pass_now = ctx.cumulative_pass_nr();
    let fresh = |at: Instant, pass: u64| now - at < STALE_CHOICE && pass_now <= pass + STALE_PASSES;
    let id = state_id(owner);
    // (That the click closed the menu before this one is not said of this one.)
    let asked = Some((ui.layer_id().id, pass_now));
    let asked = ctx.data(|d| d.get_temp::<(Id, u64)>(asked_id())) == asked;
    let state = ctx.data_mut(|d| d.get_temp::<State>(id));
    let state = state.filter(|s| !(asked && matches!(s, State::Dismissed { .. })));
    let outcome = match state {
        Some(State::Waiting {
            items,
            since,
            viewport,
            ..
        }) if now - since < STALE_WAIT => {
            let state = State::Waiting {
                items,
                since,
                viewport,
                asked: pass_now,
            };
            ctx.data_mut(|d| d.insert_temp(id, state));
            Outcome::Waiting
        }
        Some(State::Chosen { chosen, at, pass }) if fresh(at, pass) => Outcome::Chosen(chosen),
        Some(State::Dismissed { at, pass }) if fresh(at, pass) => Outcome::Dismissed,
        // None, or a stale one: start afresh.
        _ => {
            let items = items();
            if items.is_empty() || drawn(ui, &items) {
                ctx.data_mut(|d| d.remove::<State>(id));
                set_hidden(ui, false);
                return Outcome::Draw;
            }
            let viewport = ctx.viewport_id();
            let button = button_above(&ctx, at);
            ctx.data_mut(|d| {
                d.get_temp_mut_or_default::<Vec<Request>>(requests_id())
                    .push(Request {
                        owner,
                        viewport,
                        at,
                        button,
                        items: items.clone(),
                    });
                d.insert_temp(
                    id,
                    State::Waiting {
                        items,
                        since: now,
                        viewport,
                        asked: pass_now,
                    },
                );
            });
            Outcome::Waiting
        }
    };
    tracing::trace!(?owner, ?outcome, "popup as a system menu");
    match outcome {
        Outcome::Waiting => set_hidden(ui, true),
        _ => {
            ctx.data_mut(|d| d.remove::<State>(id));
            set_hidden(ui, false);
        }
    }
    outcome
}

/// The button that was just clicked, if a popup at `at` hangs from it.
fn button_above(ctx: &Context, at: Pos2) -> Option<Rect> {
    let clicked = ctx.interaction_snapshot(|now| now.clicked)?;
    let button = ctx.read_response(clicked)?.rect;
    (button.left_bottom().distance(at) < 1.0).then_some(button)
}

/// Moves the popup's layer out of sight (`true`) or back.
fn set_hidden(ui: &Ui, hidden: bool) {
    let shift = if hidden {
        TSTransform::from_translation(vec2(-1.0e6, -1.0e6))
    } else {
        TSTransform::IDENTITY
    };
    ui.ctx().set_transform_layer(ui.layer_id(), shift);
}

/// Which windows the shell shows system menus in.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Where {
    Everywhere,
    InFloatingWindows,
}

fn where_id() -> Id {
    Id::new("bae.native_menu.where")
}

/// The shell: it shows system menus, in its main window as well ([`menu`]).
pub fn shown_everywhere(ctx: &Context) {
    ctx.data_mut(|d| d.insert_temp(where_id(), Where::Everywhere));
}

/// The shell: it shows menus for what does not fit in a floating window, and none in its main
/// window (X11, where they are BAE's own: [`crate::menu_bar::windows`]).
pub fn shown_in_floating_windows(ctx: &Context) {
    ctx.data_mut(|d| d.insert_temp(where_id(), Where::InFloatingWindows));
}

fn shown_where(ctx: &Context) -> Option<Where> {
    ctx.data(|d| d.get_temp::<Where>(where_id()))
}

/// In an open popup's contents: `items` as a system menu at `at`, in every window; the path of
/// the line that was chosen. They are drawn where no shell shows them (without a window).
pub fn menu(ui: &mut Ui, at: Pos2, items: Vec<Item>) -> Option<Vec<usize>> {
    let lines = || items.clone();
    let drawn = |ui: &Ui, items: &[Item]| match shown_where(ui.ctx()) {
        Some(Where::Everywhere) => false,
        Some(Where::InFloatingWindows) => !in_os_window(ui.ctx()) || items_fit(ui, items),
        None => true,
    };
    match unless(ui, ui.id(), at, lines, drawn) {
        Outcome::Draw => scroll_within_window(ui, |ui| draw(ui, &items, &mut Vec::new())),
        Outcome::Waiting => None,
        Outcome::Dismissed => {
            ui.close();
            None
        }
        Outcome::Chosen(chosen) => {
            ui.close();
            Some(chosen.path)
        }
    }
}

/// [`menu`] below `button`, which opens it.
pub fn below(button: &Response, id: Id, items: impl FnOnce() -> Vec<Item>) -> Option<Vec<usize>> {
    let show = |ui: &mut Ui| menu(ui, button.rect.left_bottom(), items());
    let popup = egui::Popup::menu(button).id(id).show(show);
    popup.and_then(|popup| popup.inner)
}

/// [`menu`] at the pointer, for the right button on `response`.
pub fn context(response: &Response, items: impl FnOnce() -> Vec<Item>) -> Option<Vec<usize>> {
    let popup = popup_at_pointer(response).show(|ui| {
        let pointer = ui.input(|i| i.pointer.interact_pos());
        menu(ui, pointer.unwrap_or(ui.min_rect().min), items())
    });
    popup.and_then(|popup| popup.inner)
}

fn draw(ui: &mut Ui, items: &[Item], path: &mut Vec<usize>) -> Option<Vec<usize>> {
    let mut chosen = None;
    for (i, item) in items.iter().enumerate() {
        path.push(i);
        match item {
            Item::Separator => {
                ui.separator();
            }
            Item::Submenu {
                label,
                enabled,
                items,
            } => {
                ui.add_enabled_ui(*enabled, |ui| {
                    crate::widgets::menu_button(ui, label.as_str(), |ui| {
                        chosen = draw(ui, items, path).or(chosen.take());
                    });
                });
            }
            Item::Action {
                label,
                enabled,
                checked,
                ..
            } => {
                let line = ui.add_enabled_ui(*enabled, |ui| match *checked {
                    Some(mut on) => crate::widgets::checkbox(ui, &mut on, label),
                    None => ui.button(label),
                });
                if line.inner.clicked() {
                    chosen = Some(path.clone());
                    ui.close();
                }
            }
        }
        path.pop();
    }
    chosen
}

/// The shell: the menus asked for in the frame that just ran.
pub fn take_requests(ctx: &Context) -> Vec<Request> {
    ctx.data_mut(|d| d.remove_temp::<Vec<Request>>(requests_id()))
        .unwrap_or_default()
}

/// The shell: the system menu shown for `owner` closed, with the line at
/// `path` chosen (`None`: without a choice). Its popup runs it next frame.
pub fn deliver(ctx: &Context, owner: Id, path: Option<Vec<usize>>) {
    let id = state_id(owner);
    let now = Instant::now();
    let Some(State::Waiting {
        items, viewport, ..
    }) = ctx.data_mut(|d| d.get_temp::<State>(id))
    else {
        return;
    };
    let pass = ctx.cumulative_pass_nr_for(viewport);
    let state = match path.and_then(|p| chosen(&items, p)) {
        Some(chosen) => State::Chosen {
            chosen,
            at: now,
            pass,
        },
        None => State::Dismissed { at: now, pass },
    };
    ctx.data_mut(|d| d.insert_temp(id, state));
}

/// The shell: whether the popup of `owner` still waits for the menu that is shown for it. It may
/// be gone, with its panel; it starts afresh then when it opens again.
pub fn is_waiting(ctx: &Context, owner: Id) -> bool {
    let id = state_id(owner);
    let Some(State::Waiting {
        viewport, asked, ..
    }) = ctx.data_mut(|d| d.get_temp::<State>(id))
    else {
        return false;
    };
    // (None at all: the window is gone.)
    let passes = ctx.cumulative_pass_nr_for(viewport);
    let there = passes > 0 && passes <= asked + 1;
    if !there {
        ctx.data_mut(|d| d.remove::<State>(id));
    }
    there
}

/// The line at `path` of `items`, if it is one that can be chosen.
fn chosen(items: &[Item], path: Vec<usize>) -> Option<Chosen> {
    let mut level = items;
    let mut found = None;
    for (depth, i) in path.iter().enumerate() {
        match level.get(*i)? {
            Item::Submenu { items, enabled, .. } if *enabled && depth + 1 < path.len() => {
                level = items;
            }
            Item::Action {
                enabled: true,
                invocation,
                tag,
                ..
            } if depth + 1 == path.len() => {
                found = Some(Chosen {
                    path: path.clone(),
                    invocation: invocation.clone(),
                    tag: tag.clone(),
                });
            }
            _ => return None,
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{RawInput, pos2};

    fn lines(n: usize) -> Vec<Item> {
        (0..n)
            .map(|i| Item::tagged(format!("Line {i}"), true, i.to_string()))
            .collect()
    }

    /// Of an app whose shell shows system menus.
    fn with_system_menus() -> Context {
        let ctx = Context::default();
        shown_everywhere(&ctx);
        ctx
    }

    /// Runs `f` inside an open area of a pass of `viewport` whose window is
    /// `size` points, floating windows being OS windows when `os`.
    fn pass(
        ctx: &Context,
        os: bool,
        viewport: ViewportId,
        size: Vec2,
        time: f64,
        f: &mut dyn FnMut(&mut Ui),
    ) {
        ctx.set_embed_viewports(!os);
        let mut input = RawInput {
            viewport_id: viewport,
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(time),
            ..Default::default()
        };
        input.viewports.insert(viewport, Default::default());
        let mut output = ctx.run_ui(input, |ui| {
            egui::Area::new(Id::new("popup")).show(ui.ctx(), |ui| f(ui));
        });
        output.textures_delta.clear();
    }

    #[test]
    fn another_right_click_opens_the_menu_at_the_new_place() {
        let ctx = crate::testing::ctx_with_fonts();
        let mut time = 0.0;
        let mut opened_at = |events: Vec<egui::Event>| {
            time += 0.1;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut at = None;
            let mut output = ctx.run_ui(input, |ui| {
                let layer = ui.allocate_response(ui.available_size(), egui::Sense::click());
                context_menu(&layer, &mut |ui| {
                    at = Some(ui.label("Line").rect.min);
                });
            });
            output.textures_delta.clear();
            at
        };
        let button = |pos, button, pressed| egui::Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let right = egui::PointerButton::Secondary;
        for place in [egui::pos2(300.0, 200.0), egui::pos2(100.0, 50.0)] {
            opened_at(vec![egui::Event::PointerMoved(place)]);
            opened_at(vec![button(place, right, true)]);
            opened_at(vec![button(place, right, false)]);
            opened_at(vec![]);
            let at = opened_at(vec![]).expect("it is open");
            assert!(at.distance(place) < 20.0, "{at:?} for {place:?}");
        }
        // The left button closes it.
        let beside = egui::pos2(20.0, 300.0);
        let left = egui::PointerButton::Primary;
        opened_at(vec![egui::Event::PointerMoved(beside)]);
        opened_at(vec![button(beside, left, true)]);
        opened_at(vec![button(beside, left, false)]);
        assert_eq!(opened_at(vec![]), None);
    }

    /// The button goes down and up within one frame, and the shell closed the open menu as it went
    /// down: that was all that happened.
    #[test]
    fn a_quick_right_click_beside_an_open_menu_opens_the_next_one() {
        let ctx = crate::testing::ctx_with_fonts();
        shown_everywhere(&ctx);
        let mut time = 0.0;
        let mut requests = |events: Vec<egui::Event>| {
            time += 0.1;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0))),
                time: Some(time),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let layer = ui.allocate_response(ui.available_size(), egui::Sense::click());
                context(&layer, || lines(3));
            });
            output.textures_delta.clear();
            take_requests(&ctx)
        };
        let click = |pos| {
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            vec![egui::Event::PointerMoved(pos), button(true), button(false)]
        };
        requests(vec![]);
        for place in [pos2(300.0, 200.0), pos2(100.0, 50.0), pos2(100.0, 50.0)] {
            let [request] = &requests(click(place))[..] else {
                panic!("no menu at {place:?}");
            };
            assert_eq!(request.at, place);
            requests(vec![]);
            deliver(&ctx, request.owner, None);
        }
        // Closed without another click.
        assert!(requests(vec![]).is_empty() && requests(vec![]).is_empty());
        assert!(!egui::Popup::is_any_open(&ctx));
    }

    #[test]
    fn tall_popups_stay_inside_main_and_floating_windows() {
        for viewport in [ViewportId::ROOT, ViewportId::from_hash_of("float")] {
            let ctx = Context::default();
            let size = vec2(320.0, 180.0);
            let mut height = 0.0;
            for step in 0..3 {
                pass(&ctx, true, viewport, size, step as f64, &mut |ui| {
                    scroll_within_window(ui, |ui| {
                        for _ in 0..40 {
                            ui.allocate_space(vec2(120.0, 20.0));
                        }
                    });
                    height = ui.min_rect().height();
                });
            }
            assert!(height > 0.0 && height < size.y, "menu height {height}");
        }
    }

    #[test]
    fn wheel_reaches_the_last_menu_row_at_150_percent() {
        let ctx = Context::default();
        let size = vec2(320.0, 180.0);
        let mut visible = false;
        for frame in 0..15 {
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(frame as f64 / 60.0),
                events: vec![egui::Event::PointerMoved(Pos2::new(50.0, 50.0))],
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(1.5);
            if frame > 2 {
                input.events.push(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: vec2(0.0, -180.0),
                    modifiers: egui::Modifiers::NONE,
                    phase: egui::TouchPhase::Move,
                });
            }
            let mut output = ctx.run_ui(input, |ui| {
                egui::Area::new(Id::new("wheel"))
                    .fixed_pos(Pos2::new(4.0, 4.0))
                    .show(ui.ctx(), |ui| {
                        scroll_within_window(ui, |ui| {
                            for _ in 0..40 {
                                let (_, rect) = ui.allocate_space(vec2(120.0, 20.0));
                                visible = ui.clip_rect().contains(rect.center())
                                    && ui.ctx().content_rect().contains(rect.center());
                            }
                        });
                    });
            });
            output.textures_delta.clear();
            if frame == 2 {
                assert!(!visible);
            }
        }
        assert!(visible);
    }

    #[test]
    fn a_menu_that_fits_or_in_the_main_window_is_drawn() {
        let ctx = with_system_menus();
        let small = vec2(300.0, 200.0);
        let float = ViewportId::from_hash_of("float");
        let mut out = None;
        // Main window: drawn, however small.
        pass(&ctx, true, ViewportId::ROOT, small, 0.0, &mut |ui| {
            out = Some(instead_of_popup(ui, Id::new("m"), Pos2::ZERO, || lines(40)));
        });
        assert_eq!(out, Some(Outcome::Draw));
        // Floating windows drawn inside the main one: drawn.
        pass(&ctx, false, float, small, 0.0, &mut |ui| {
            out = Some(instead_of_popup(ui, Id::new("m"), Pos2::ZERO, || lines(40)));
        });
        assert_eq!(out, Some(Outcome::Draw));
        // An OS window it fits in: drawn.
        pass(&ctx, true, float, small, 0.0, &mut |ui| {
            out = Some(instead_of_popup(ui, Id::new("m"), Pos2::ZERO, || lines(3)));
        });
        assert_eq!(out, Some(Outcome::Draw));
        assert!(take_requests(&ctx).is_empty());
    }

    /// On Linux a right click in a small floating panel opened nothing.
    #[test]
    fn a_menu_nobody_would_show_is_drawn_however_long() {
        let ctx = Context::default();
        let float = ViewportId::from_hash_of("float");
        let mut out = None;
        pass(&ctx, true, float, vec2(360.0, 420.0), 0.0, &mut |ui| {
            out = Some(instead_of_popup(ui, Id::new("m"), Pos2::ZERO, || lines(40)));
        });
        assert_eq!(out, Some(Outcome::Draw));
        assert!(take_requests(&ctx).is_empty());
    }

    #[test]
    fn a_menu_of_the_systems_is_one_in_the_main_window_where_the_shell_shows_them() {
        let ctx = Context::default();
        let at = Pos2::new(20.0, 30.0);
        let small = vec2(300.0, 200.0);
        let root = ViewportId::ROOT;
        let lines = || {
            vec![
                Item::info("Glow"),
                Item::Separator,
                Item::tagged("Clear", true, ""),
            ]
        };
        let mut out = None;
        // No shell: drawn.
        pass(&ctx, false, root, small, 0.0, &mut |ui| {
            out = menu(ui, at, lines());
        });
        assert_eq!((out.clone(), take_requests(&ctx).len()), (None, 0));
        shown_everywhere(&ctx);
        pass(&ctx, true, root, small, 0.1, &mut |ui| {
            out = menu(ui, at, lines());
        });
        let requests = take_requests(&ctx);
        assert_eq!((out.clone(), requests.len()), (None, 1));
        assert_eq!((requests[0].viewport, requests[0].at), (root, at));
        deliver(&ctx, requests[0].owner, Some(vec![2]));
        pass(&ctx, true, root, small, 0.2, &mut |ui| {
            out = menu(ui, at, lines());
        });
        assert_eq!(out, Some(vec![2]));
        assert!(take_requests(&ctx).is_empty());
    }

    #[test]
    fn a_menu_too_tall_for_its_os_window_waits_for_the_system_menu() {
        let ctx = with_system_menus();
        let float = ViewportId::from_hash_of("float");
        let owner = Id::new("menu");
        let at = Pos2::new(20.0, 30.0);
        let small = vec2(300.0, 200.0);
        let mut out = None;
        pass(&ctx, true, float, small, 0.0, &mut |ui| {
            out = Some(instead_of_popup(ui, owner, at, || lines(30)));
        });
        assert_eq!(out, Some(Outcome::Waiting));
        let requests = take_requests(&ctx);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].owner, owner);
        assert_eq!(requests[0].viewport, float);
        assert_eq!((requests[0].at, requests[0].button), (at, None));
        assert_eq!(requests[0].items.len(), 30);
        // Still open next frame, nothing asked again.
        pass(&ctx, true, float, small, 0.1, &mut |ui| {
            out = Some(instead_of_popup(ui, owner, at, || lines(30)));
        });
        assert_eq!(out, Some(Outcome::Waiting));
        assert!(take_requests(&ctx).is_empty());
        // Line 7 chosen: the popup runs it once.
        deliver(&ctx, owner, Some(vec![7]));
        pass(&ctx, true, float, small, 0.2, &mut |ui| {
            out = Some(instead_of_popup(ui, owner, at, || lines(30)));
        });
        let Some(Outcome::Chosen(c)) = out.clone() else {
            panic!("{out:?}");
        };
        assert_eq!(c.tag.as_deref(), Some("7"));
        assert_eq!(c.path, [7]);
        // Opened again later: asked again.
        pass(&ctx, true, float, small, 5.0, &mut |ui| {
            out = Some(instead_of_popup(ui, owner, at, || lines(30)));
        });
        assert_eq!(out, Some(Outcome::Waiting));
        deliver(&ctx, owner, None);
        pass(&ctx, true, float, small, 5.1, &mut |ui| {
            out = Some(instead_of_popup(ui, owner, at, || lines(30)));
        });
        assert_eq!(out, Some(Outcome::Dismissed));
    }

    /// A list as high as the screen must not lie over the button that opened it: another click
    /// there would choose a line.
    #[test]
    fn a_list_is_asked_for_with_its_button() {
        let ctx = with_system_menus();
        ctx.set_embed_viewports(false);
        let float = ViewportId::from_hash_of("float");
        let frame = |events: Vec<egui::Event>| {
            let mut input = RawInput {
                viewport_id: float,
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(300.0, 200.0))),
                events,
                ..Default::default()
            };
            input.viewports.insert(float, Default::default());
            let mut button = Rect::NOTHING;
            let mut output = ctx.run_ui(input, |ui| {
                let field = ui.button("Normal");
                button = field.rect;
                egui::Popup::menu(&field).show(|ui| {
                    let below = field.rect.left_bottom();
                    instead_of_popup(ui, Id::new("list"), below, || lines(40));
                });
            });
            output.textures_delta.clear();
            button
        };
        let button = frame(vec![]);
        let pos = button.center();
        frame(vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            }]);
        }
        let requests = take_requests(&ctx);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].button, Some(button));
    }

    /// No frame runs while the system menu is open: a choice made after it
    /// stayed open a long time still runs.
    #[test]
    fn a_choice_after_a_long_open_menu_still_runs() {
        let ctx = with_system_menus();
        let float = ViewportId::from_hash_of("float");
        let owner = Id::new("menu");
        let small = vec2(300.0, 200.0);
        let mut out = None;
        pass(&ctx, true, float, small, 1.0, &mut |ui| {
            out = Some(instead_of_popup(ui, owner, Pos2::ZERO, || lines(30)));
        });
        assert_eq!(out, Some(Outcome::Waiting));
        let _ = take_requests(&ctx);
        deliver(&ctx, owner, Some(vec![2]));
        pass(&ctx, true, float, small, 31.0, &mut |ui| {
            out = Some(instead_of_popup(ui, owner, Pos2::ZERO, || lines(30)));
        });
        assert!(
            matches!(out, Some(Outcome::Chosen(ref c)) if c.path == [2]),
            "{out:?}"
        );
    }

    /// The popup closed while its system menu was open (its window closed,
    /// say): the choice or dismissal handed back is not taken; opening the
    /// popup again later asks for a system menu again (not closing at once,
    /// not running an old choice).
    #[test]
    fn a_popup_closed_during_its_menu_opens_again_later() {
        let ctx = with_system_menus();
        let float = ViewportId::from_hash_of("float");
        let owner = Id::new("menu");
        let small = vec2(300.0, 200.0);
        for back in [None, Some(vec![4])] {
            let mut out = None;
            pass(&ctx, true, float, small, 0.0, &mut |ui| {
                out = Some(instead_of_popup(ui, owner, Pos2::ZERO, || lines(30)));
            });
            assert_eq!(out, Some(Outcome::Waiting));
            assert_eq!(take_requests(&ctx).len(), 1);
            deliver(&ctx, owner, back.clone());
            // The popup is gone: frames run without it.
            for _ in 0..5 {
                pass(&ctx, true, float, small, 0.0, &mut |_| {});
            }
            pass(&ctx, true, float, small, 0.0, &mut |ui| {
                out = Some(instead_of_popup(ui, owner, Pos2::ZERO, || lines(30)));
            });
            assert_eq!(out, Some(Outcome::Waiting), "{back:?}");
            assert_eq!(take_requests(&ctx).len(), 1, "{back:?}");
            deliver(&ctx, owner, None);
            pass(&ctx, true, float, small, 0.0, &mut |ui| {
                out = Some(instead_of_popup(ui, owner, Pos2::ZERO, || lines(30)));
            });
            assert_eq!(out, Some(Outcome::Dismissed));
        }
    }

    /// The same, by time: a choice handed back long ago is not taken.
    #[test]
    fn an_old_choice_is_not_taken() {
        let ctx = with_system_menus();
        let float = ViewportId::from_hash_of("float");
        let owner = Id::new("menu");
        let small = vec2(300.0, 200.0);
        let long_ago = Instant::now() - Duration::from_secs(10);
        for state in [
            State::Dismissed {
                at: long_ago,
                pass: 0,
            },
            State::Chosen {
                chosen: Chosen {
                    path: vec![1],
                    invocation: None,
                    tag: Some("1".into()),
                },
                at: long_ago,
                pass: 0,
            },
        ] {
            ctx.data_mut(|d| d.insert_temp(state_id(owner), state));
            let mut out = None;
            pass(&ctx, true, float, small, 0.0, &mut |ui| {
                out = Some(instead_of_popup(ui, owner, Pos2::ZERO, || lines(30)));
            });
            assert_eq!(out, Some(Outcome::Waiting));
            let _ = take_requests(&ctx);
            deliver(&ctx, owner, None);
        }
    }

    /// A menu whose own lines fit but one submenu does not: a system menu.
    #[test]
    fn a_submenu_too_tall_makes_the_menu_a_system_menu() {
        let ctx = with_system_menus();
        let float = ViewportId::from_hash_of("float");
        let mut out = None;
        pass(&ctx, true, float, vec2(300.0, 200.0), 0.0, &mut |ui| {
            let items = || {
                vec![
                    Item::tagged("Hide This", true, "hide"),
                    Item::Submenu {
                        label: "Columns".into(),
                        enabled: true,
                        items: lines(20),
                    },
                ]
            };
            out = Some(instead_of_popup(ui, Id::new("cols"), Pos2::ZERO, items));
        });
        assert_eq!(out, Some(Outcome::Waiting));
    }

    #[test]
    fn only_enabled_lines_and_submenu_lines_can_be_chosen() {
        let items = vec![
            Item::tagged("A", true, "a"),
            Item::tagged("B", false, "b"),
            Item::Separator,
            Item::Submenu {
                label: "Sub".into(),
                enabled: true,
                items: vec![Item::command("C", true, Invocation::new("c.run"))],
            },
            Item::Submenu {
                label: "Off".into(),
                enabled: false,
                items: vec![Item::tagged("D", true, "d")],
            },
        ];
        assert_eq!(chosen(&items, vec![0]).unwrap().tag.as_deref(), Some("a"));
        assert!(chosen(&items, vec![1]).is_none());
        assert!(chosen(&items, vec![2]).is_none());
        assert_eq!(
            chosen(&items, vec![3, 0]).unwrap().invocation,
            Some(Invocation::new("c.run"))
        );
        assert!(chosen(&items, vec![3]).is_none());
        assert!(chosen(&items, vec![4, 0]).is_none());
        assert!(chosen(&items, vec![9]).is_none());
    }

    #[test]
    fn a_list_checks_its_selected_line_and_keeps_separators() {
        let items = list(&[Some("Normal"), None, Some("Add")], Some(2), |_| true);
        assert_eq!(items[1], Item::Separator);
        assert_eq!(
            items[2],
            Item::Action {
                label: "Add".into(),
                enabled: true,
                checked: Some(true),
                invocation: None,
                tag: Some("2".into()),
            }
        );
        assert!(matches!(
            items[0],
            Item::Action {
                checked: Some(false),
                ..
            }
        ));
    }
}
