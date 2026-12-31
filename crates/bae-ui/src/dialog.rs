//! Module dialogs: modal windows drawn over the workbench, such as AE's
//! Composition Settings, Solid Settings or the Preferences window.
//!
//! A feature crate registers a [`DialogHost`] in `bae_app::Registry<dyn DialogHost>`
//! (id = module name). Every frame, after the dock, the workbench calls
//! [`DialogHost::ui`] with a [`PanelContext`]; requests made through it (commands,
//! opening panels) are applied after the frame like a panel's, so a dialog's OK is
//! one command and one undo step. While any host reports [`DialogHost::is_open`],
//! the workbench treats the frame as modal ([`crate::panel::modal_open`]): no
//! shortcuts and no panel keys reach the project behind the dialog.
//!
//! [`window`] draws AE 26's look: its own title bar with the title, draggable
//! by it, centered over the main window when it opens, the main window not
//! dimmed but blocked. [`buttons`] draws OK / Cancel as AE's round buttons in
//! the platform's order (Windows: OK, Cancel; macOS: Cancel, OK at the far
//! right) and maps Enter / Esc to them. The controls AE's dialogs share are
//! here too, so every dialog looks the same: [`group_box`] (a border with the
//! title, a checkbox or a dropdown set into its top edge), [`tabs`],
//! [`dropdown`] (with greyed entries and separators), [`button`] and [`row`].
//!
//! ```
//! use bae_app::Resources;
//! use bae_ui::dialog::{self, DialogHost, Outcome};
//! use bae_ui::PanelContext;
//! use std::sync::Mutex;
//!
//! #[derive(Default)]
//! struct Rename { open: Mutex<Option<String>> }
//!
//! impl DialogHost for Rename {
//!     fn is_open(&self, _: &Resources) -> bool {
//!         self.open.lock().unwrap().is_some()
//!     }
//!     fn ui(&self, ctx: &egui::Context, cx: &mut PanelContext<'_>) {
//!         let mut open = self.open.lock().unwrap();
//!         let Some(name) = open.as_mut() else { return };
//!         let shown = dialog::window(ctx, egui::Id::new("rename"), "Rename", |ui| {
//!             ui.text_edit_singleline(name);
//!             dialog::buttons(ui, true)
//!         });
//!         match shown {
//!             Some(Outcome::Ok) => {
//!                 cx.invoke_with("attr.set", serde_json::json!({"name": name.clone()}));
//!                 *open = None;
//!             }
//!             Some(Outcome::Cancel) => *open = None,
//!             _ => {}
//!         }
//!     }
//! }
//! ```

use bae_app::Resources;
use egui::{
    Align, Align2, Color32, CornerRadius, FontId, Id, Layout, Order, Pos2, Rect, Sense, Stroke, Ui,
    UiBuilder, Vec2, pos2, vec2,
};

use crate::a11y::Accessible;
use crate::color_picker::main_pass;
use crate::i18n::tr;
use crate::panel::PanelContext;
use crate::theme::{self, color};
use crate::widgets;

/// Dialogs of one module, drawn by the workbench over the dock.
pub trait DialogHost: Send + Sync + 'static {
    /// Whether one of this module's dialogs is open. While any host's is, the
    /// workbench routes no shortcuts or panel keys to the project.
    fn is_open(&self, resources: &Resources) -> bool;

    /// Esc is this module's now, though the project can be used meanwhile
    /// ([`DialogHost::is_open`] is false): what it is bound to does not run.
    fn takes_escape(&self, _: &Resources) -> bool {
        false
    }

    /// Draw the open dialogs. Called every frame after the dock (also when
    /// [`DialogHost::is_open`] is false, so a host may open a dialog itself).
    fn ui(&self, ctx: &egui::Context, cx: &mut PanelContext<'_>);
}

/// What a dialog's buttons or keys did this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Still open.
    None,
    /// OK (the button or Enter).
    Ok,
    /// Cancel (the button, Esc or the title bar's close button).
    Cancel,
}

// AE 26's dialog look, measured on macOS AE 26.2 (Output Module Settings,
// Accessibility Color Contrast off).

/// Background of dialog windows.
pub const DIALOG_BG: Color32 = Color32::from_rgb(0x1d, 0x1d, 0x1d);
/// Height of a dialog's title bar.
pub const TITLE_BAR_H: f32 = 32.0;
/// Space between the window's edges (below the title bar) and the controls.
pub const MARGIN: f32 = 20.0;
/// Height of a dialog's dropdowns and buttons.
pub const CONTROL_H: f32 = 24.0;
/// Between a label and its control ([`label_to`], [`at_x`]).
pub const LABEL_GAP: f32 = 8.0;
/// Width of the contents of [`ask_name`]'s and [`busy`]'s boxes.
const ASK_NAME_W: f32 = 360.0;
/// Labels and values of a disabled control.
pub const TEXT_DISABLED: Color32 = Color32::from_rgb(0x6a, 0x6a, 0x6a);

pub(crate) const TITLE_BG: Color32 = Color32::from_rgb(0x23, 0x28, 0x2a);
pub(crate) const TITLE_INK: Color32 = Color32::from_rgb(0x9f, 0xa4, 0xa6);
const TITLE_SIZE: f32 = 14.4;
/// macOS 26 rounds windows by 16 pt, Windows 11 by 8.
const CORNER: f32 = if cfg!(target_os = "macos") { 16.0 } else { 8.0 };
const WELL: Color32 = Color32::from_rgb(0x0e, 0x0e, 0x0e);
const WELL_HOVER: Color32 = Color32::from_rgb(0x16, 0x16, 0x16);
const WELL_BORDER: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
/// A dropdown's border while its menu is open (the well turns black).
const WELL_OPEN_BORDER: Color32 = Color32::from_rgb(0x6a, 0x6a, 0x6a);
const WELL_DISABLED: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
const WELL_RADIUS: f32 = 4.0;
const GROUP_BORDER: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
const GROUP_RADIUS: f32 = 4.0;
const MENU_BORDER: Color32 = Color32::from_rgb(0x4b, 0x4b, 0x4b);
const MENU_TEXT: Color32 = Color32::from_rgb(0xeb, 0xeb, 0xeb);
const MENU_DISABLED: Color32 = Color32::from_rgb(0x6a, 0x6a, 0x6a);
const MENU_HOVER: Color32 = Color32::from_rgb(0x34, 0x34, 0x34);
const MENU_HOVER_TEXT: Color32 = Color32::WHITE;
pub(crate) const MENU_CHECK: Color32 = Color32::from_rgb(0x5e, 0xaa, 0xf7);
const MENU_ROW_H: f32 = 24.0;
const MENU_SEPARATOR_H: f32 = 8.0;
const MENU_PAD: f32 = 3.0;
pub(crate) const OK_FILL: Color32 = Color32::from_rgb(0x06, 0x6c, 0xe7);
pub(crate) const OK_HOVER: Color32 = Color32::from_rgb(0x1a, 0x7c, 0xf0);
/// Alerts' icons: warning, error, information.
pub(crate) const ALERT_WARNING: Color32 = Color32::from_rgb(0xf2, 0x8c, 0x1a);
pub(crate) const ALERT_ERROR: Color32 = Color32::from_rgb(0xe3, 0x4a, 0x3c);
const BUTTON_BORDER: Color32 = Color32::from_rgb(0x4b, 0x4b, 0x4b);
const BUTTON_BORDER_HOVER: Color32 = Color32::from_rgb(0x6a, 0x6a, 0x6a);

/// Draw a modal dialog window titled `title` (translate it first). The window
/// has AE's title bar and can be dragged by it; it opens centered over the
/// main window and is not resizable. Clicks on the rest of the window are
/// blocked (the background is not dimmed, like AE). The controls start
/// [`MARGIN`] inside the window. Returns `add_contents`' result; `None` when
/// the title bar's close button (Windows) was clicked (treat it as Cancel;
/// [`closed_by_title_bar`] tells it apart from a frame where the window was
/// not shown).
pub fn window<R>(
    ctx: &egui::Context,
    id: Id,
    title: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    window_inset(
        ctx,
        id,
        title,
        egui::Margin::same(MARGIN as i8),
        add_contents,
    )
}

/// [`window`] with the controls `inset` from its edges instead of
/// [`MARGIN`] (a dialog whose AE margins differ, the Gradient Editor's).
pub fn window_inset<R>(
    ctx: &egui::Context,
    id: Id,
    title: &str,
    inset: egui::Margin,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    show_window(
        ctx,
        id,
        title,
        inset,
        !cfg!(target_os = "macos"),
        add_contents,
    )
}

/// [`window`] without an inset and with a close button in its title bar on
/// every platform: a web page's window (a CEP extension's modal dialog, an
/// operating-system window with a close button in AE).
pub fn page_window<R>(
    ctx: &egui::Context,
    id: Id,
    title: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    show_window(ctx, id, title, egui::Margin::ZERO, true, add_contents)
}

fn show_window<R>(
    ctx: &egui::Context,
    id: Id,
    title: &str,
    inset: egui::Margin,
    close_button: bool,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let mut add = Some(add_contents);
    let mut out = None;
    let keep = show_window_dyn(ctx, id, title, inset, close_button, &mut |ui| {
        out = add.take().map(|add| add(ui));
    });
    out.filter(|_| keep)
}

/// The dialog `id` is in the middle of the app's window again, wherever it was moved.
pub fn center_again(ctx: &egui::Context, id: Id) {
    ctx.data_mut(|d| d.remove::<Pos2>(id.with("center")));
}

type WorkArea = std::sync::Arc<dyn Fn() -> Option<Rect> + Send + Sync>;

/// Supply the current monitor work area in client-relative logical points.
/// Query it only while a dialog is open, including while moving between displays.
pub fn set_work_area(ctx: &egui::Context, read: impl Fn() -> Option<Rect> + Send + Sync + 'static) {
    ctx.data_mut(|d| {
        d.insert_temp(
            Id::new("dialog_work"),
            std::sync::Arc::new(read) as WorkArea,
        )
    });
}

pub(crate) fn work_area(ctx: &egui::Context) -> Rect {
    let client = ctx.content_rect();
    ctx.data(|d| d.get_temp::<WorkArea>(Id::new("dialog_work")))
        .and_then(|read| read())
        .map(|r| client.intersect(r / ctx.zoom_factor()))
        .filter(Rect::is_positive)
        .unwrap_or(client)
}

/// Whether the dialog `id` was in this window in the previous pass; if not, it is opened now. (Its
/// panel may have been in another window before, and each counts its own passes.)
fn was_shown(ctx: &egui::Context, id: Id) -> bool {
    let last = ctx.data(|d| d.get_temp::<(egui::ViewportId, u64)>(id.with("pass")));
    let here = last.filter(|(window, _)| *window == ctx.viewport_id());
    here.is_some_and(|(_, pass)| pass + 1 >= main_pass(ctx))
}

/// [`show_window`]'s body, compiled once for every dialog (not once per
/// contents closure). Whether the contents' result counts: not when the title
/// bar closed the window or the window was not shown.
fn show_window_dyn(
    ctx: &egui::Context,
    id: Id,
    title: &str,
    inset: egui::Margin,
    close_button: bool,
    add_contents: &mut dyn FnMut(&mut Ui),
) -> bool {
    // Newly opened (not shown in the previous pass): center it again and put
    // it on top.
    let opened = !was_shown(ctx, id);
    let shown = (ctx.viewport_id(), main_pass(ctx));
    ctx.data_mut(|d| d.insert_temp(id.with("pass"), shown));
    block_background(ctx, id);
    // Where the window's center is: dragging the title bar moves it.
    let work = work_area(ctx);
    let center_id = id.with("center");
    let placed = ctx.data_mut(|d| d.remove_temp::<Pos2>(id.with("place")));
    let mut center = ctx
        .data(|d| d.get_temp::<Pos2>(center_id))
        .filter(|_| !opened)
        .or(placed)
        .unwrap_or_else(|| work.center());
    let frame = egui::Frame::window(&ctx.global_style())
        .fill(DIALOG_BG)
        .stroke(Stroke::new(1.0, color::DIVIDER))
        .corner_radius(CORNER)
        .inner_margin(0);
    let w = egui::Window::new(title)
        .constrain_to(work)
        .id(id)
        .order(Order::Foreground)
        .frame(frame)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .movable(false)
        .pivot(Align2::CENTER_CENTER)
        .current_pos(center);
    take_enter(ctx);
    // Esc with a menu open closes only the menu (AE): egui closes the popup
    // itself when its contents run, after which [`keys`] must not cancel.
    if egui::Popup::is_any_open(ctx) && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        let pass = ctx.cumulative_pass_nr();
        ctx.data_mut(|d| d.insert_temp(menu_escape_id(), pass));
    }
    let mut closed = false;
    let shown = w.show(ctx, |ui| {
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        let top = ui.cursor().min;
        ui.add_space(TITLE_BAR_H);
        egui::Frame::new().inner_margin(inset).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
            // The first sizing pass measures the unmodified form. Keep that
            // layout (including widget ids) whenever it fits.
            let measure = id.with("form_size");
            let footer = ui.layer_id().id.with("button_row");
            type Measurement = (Vec2, bool, Option<(Vec2, Vec2)>);
            let (size, buttons, previous) = ctx
                .data(|d| d.get_temp::<Measurement>(measure))
                .unwrap_or_default();
            let limit =
                (work.size() - frame.total_margin().sum() - inset.sum() - vec2(0., TITLE_BAR_H))
                    .max(Vec2::ZERO);
            let visible = size.min(limit);
            let scrolling = visible != size;
            let row = (scrolling && buttons).then(|| {
                let mut row = Rect::from_min_size(ui.cursor().min, visible);
                row.min.y = row.max.y - CONTROL_H;
                row
            });
            ctx.data_mut(|d| d.insert_temp(footer, row));
            let measured = if scrolling {
                let bottom = if buttons { CONTROL_H + 6. } else { 0. };
                ui.set_min_size(visible);
                ui.set_max_size(visible);
                let body = egui::ScrollArea::both()
                    .max_height((visible.y - bottom).max(0.))
                    .min_scrolled_height(0.)
                    .min_scrolled_width(0.)
                    .show(ui, add_contents);
                body.content_size + vec2(0., if buttons { CONTROL_H } else { 0. })
            } else {
                add_contents(ui);
                ui.min_size()
            };
            // A nested list can shrink to the offered height only inside the
            // scroll area. Retry plain layout only when that measurement or
            // the work area changes, not on every frame after a failed retry.
            let inside = scrolling.then_some((limit, measured));
            let next = if scrolling
                && measured.min(limit) == measured
                && previous.is_none_or(|old| Some(old) == inside)
            {
                size
            } else {
                measured
            };
            ctx.data_mut(|d| {
                let has_buttons = d.remove_temp::<Option<Rect>>(footer).is_none();
                d.insert_temp(measure, (next, has_buttons, inside));
            });
            if scrolling != (next.min(limit) != next) {
                ctx.request_discard("fit dialog to work area");
            }
        });
        let bar = Rect::from_min_size(top, vec2(ui.min_rect().width(), TITLE_BAR_H));
        let (moved, close) = title_bar(ui, id, bar, title, close_button);
        let bounds =
            work.shrink2((ui.min_size() + frame.total_margin().sum()).min(work.size()) * 0.5);
        center = bounds.clamp(center + moved);
        closed = close;
    });
    ctx.data_mut(|d| d.insert_temp(center_id, center));
    let layer = egui::LayerId::new(Order::Foreground, id);
    if opened {
        ctx.move_to_top(layer);
    }
    // egui raises an area that is clicked, so a click outside the dialog
    // raises the blocker; as its sublayer the dialog is always drawn (and hit)
    // right above it. Popups the dialog opens stay above both.
    ctx.set_sublayer(blocker_layer(id), layer);
    ctx.data_mut(|d| d.insert_temp(id.with("closed"), closed));
    !closed && shown.is_some()
}

pub(crate) fn title_colors(appearance: theme::Appearance) -> (Color32, Color32) {
    let ink = if appearance == theme::Appearance::Light {
        color::TEXT_STRONG
    } else {
        TITLE_INK
    };
    (theme::title_gray(TITLE_BG, appearance), ink)
}

/// Paints the title bar in `bar` (the window's top) and lets it drag the
/// window. Returns how far it was dragged and whether its close button (AE's
/// dialogs have one on Windows, none on macOS) was clicked.
fn title_bar(ui: &Ui, id: Id, bar: Rect, title: &str, close_button: bool) -> (Vec2, bool) {
    let drag = ui
        .interact(bar, id.with("title_bar"), Sense::drag())
        .labeled(egui::WidgetType::Label, title);
    let p = ui.painter();
    let r = CORNER as u8;
    let (background, ink) = title_colors(theme::appearance());
    p.rect_filled(
        bar,
        CornerRadius {
            nw: r,
            ne: r,
            sw: 0,
            se: 0,
        },
        background,
    );
    let font = theme::bold(ui.ctx(), TITLE_SIZE).unwrap_or(FontId::proportional(TITLE_SIZE));
    p.with_clip_rect(bar.shrink2(vec2(MARGIN, 0.0))).text(
        pos2(bar.left() + MARGIN + 1.0, bar.center().y),
        Align2::LEFT_CENTER,
        title,
        font,
        ink,
    );
    let mut close = false;
    if close_button {
        let rect = Rect::from_min_max(pos2(bar.right() - 46.0, bar.top()), bar.right_bottom());
        let resp = ui
            .interact(rect, id.with("title_close"), Sense::click())
            .labeled(egui::WidgetType::Button, tr("Close Window"));
        let ink = if resp.hovered() {
            p.rect_filled(
                rect,
                CornerRadius {
                    ne: r,
                    ..Default::default()
                },
                Color32::from_rgb(0xc4, 0x2b, 0x1c),
            );
            color::ON_ACCENT
        } else {
            ink
        };
        widgets::paint_cross(
            p,
            Rect::from_center_size(rect.center(), Vec2::splat(14.0)),
            ink,
        );
        close = resp.clicked();
    }
    (drag.drag_delta(), close)
}

/// Whether the dialog `id` was closed with its title bar button this frame.
pub fn closed_by_title_bar(ctx: &egui::Context, id: Id) -> bool {
    ctx.data(|d| d.get_temp::<bool>(id.with("closed")))
        .unwrap_or(false)
}

/// The dialog `id` opens with its middle at `center`, not in the middle of the main window: call
/// it before the dialog is drawn for the first time.
pub fn place(ctx: &egui::Context, id: Id, center: Pos2) {
    ctx.data_mut(|d| d.insert_temp(id.with("place"), center));
}

/// Where the middle of the dialog `id` is, or was when it closed.
pub fn center(ctx: &egui::Context, id: Id) -> Option<Pos2> {
    ctx.data(|d| d.get_temp(id.with("center")))
}

/// The windows a dialog was shown in, in the order they opened one, each with the main window's
/// pass that showed it last.
type ShownIn = Vec<(egui::ViewportId, u64)>;

fn shown_in() -> Id {
    Id::new("bae-ui.dialog.shown-in")
}

/// A dialog is open in this window.
pub(crate) fn note_open(ctx: &egui::Context) {
    let (window, now) = (ctx.viewport_id(), main_pass(ctx));
    ctx.data_mut(|d| {
        let shown: &mut ShownIn = d.get_temp_mut_or_default(shown_in());
        shown.retain(|(_, pass)| pass + 1 >= now);
        match shown.iter_mut().find(|(there, _)| *there == window) {
            Some((_, pass)) => *pass = now,
            None => shown.push((window, now)),
        }
    });
}

/// The windows with an open dialog: the main one, then the floating ones in the order they opened
/// theirs. A panel draws those of its own (a marker's in the Timeline, the Color Picker) in the
/// window it is in.
pub fn open_in(ctx: &egui::Context) -> Vec<egui::ViewportId> {
    let now = main_pass(ctx);
    let shown: ShownIn = (ctx.data(|d| d.get_temp(shown_in()))).unwrap_or_default();
    let still = shown.into_iter().filter(|(_, pass)| pass + 1 >= now);
    let (mut open, floating): (Vec<_>, Vec<_>) = still
        .map(|(window, _)| window)
        .partition(|window| *window == egui::ViewportId::ROOT);
    open.extend(floating);
    open
}

/// The layer of [`block_background`] for the dialog `id`.
/// For custom dialogs, make the foreground area a sublayer of this
/// layer each pass to keep it clickable after the background is raised.
pub fn blocker_layer(id: Id) -> egui::LayerId {
    egui::LayerId::new(Order::Foreground, id.with("blocker"))
}

/// An invisible layer over the whole window, below the dialog, that eats
/// clicks and drags meant for the panels behind it (the workspace bar, the
/// panels, the title bar's controls: AE's dialogs are modal). Alone: BAE is at
/// work, and nothing says so.
pub fn block_background(ctx: &egui::Context, id: Id) {
    note_open(ctx);
    let rect = ctx.content_rect();
    crate::panel::set_see_through(ctx, blocker_layer(id).id);
    egui::Area::new(blocker_layer(id).id)
        .order(Order::Foreground)
        .fixed_pos(rect.min)
        .interactable(true)
        .show(ctx, |ui| {
            ui.allocate_rect(rect, Sense::click_and_drag());
        });
}

/// OK and Cancel at the bottom right in the platform's order, with Enter as OK
/// (when `ok_enabled`) and Esc as Cancel.
pub fn buttons(ui: &mut Ui, ok_enabled: bool) -> Outcome {
    buttons_labeled(ui, ok_enabled, tr("OK"), tr("Cancel"))
}

/// [`buttons`] with other labels (e.g. "Import" / "Cancel").
pub fn buttons_labeled(ui: &mut Ui, ok_enabled: bool, ok: &str, cancel: &str) -> Outcome {
    ui.add_space(9.0);
    button_row(ui, ok_enabled, ok, cancel)
}

/// [`buttons_labeled`] without the space above, for a row that has something
/// at its left.
pub fn button_row(ui: &mut Ui, ok_enabled: bool, ok: &str, cancel: &str) -> Outcome {
    // A scrollable form reserves this strip outside the scrolling clip.
    let footer = ui.layer_id().id.with("button_row");
    let mut fixed;
    let ui = if let Some(rect) = ui
        .data_mut(|d| d.remove_temp::<Option<Rect>>(footer))
        .flatten()
    {
        fixed = ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min)),
        );
        fixed.set_clip_rect(rect);
        &mut fixed
    } else {
        ui
    };
    let mut out = Outcome::None;
    // One row high: a right-to-left layout straight in a vertical one would
    // take all the height the window offers and leave a gap above the row.
    let row = vec2(ui.available_width(), CONTROL_H);
    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        // Right to left: the first button drawn is the rightmost.
        let mac = cfg!(target_os = "macos");
        let order: [bool; 2] = if mac { [true, false] } else { [false, true] };
        for is_ok in order {
            if is_ok {
                if pill(ui, ok, true, ok_enabled).clicked() {
                    out = Outcome::Ok;
                }
            } else if pill(ui, cancel, false, true).clicked() {
                out = Outcome::Cancel;
            }
        }
    });
    if out == Outcome::None {
        out = keys(ui.ctx(), ok_enabled);
    }
    out
}

/// AE 26's round dialog button: the default one (OK) solid blue with white
/// text, the others outlined. 24 pt high, at least 53 wide.
pub fn pill(ui: &mut Ui, label: &str, default: bool, enabled: bool) -> egui::Response {
    pill_width(ui, label, default, enabled, 53.0)
}

/// [`pill`] at least `min_width` wide (AE stacks OK / Cancel of one width).
pub fn pill_width(
    ui: &mut Ui,
    label: &str,
    default: bool,
    enabled: bool,
    min_width: f32,
) -> egui::Response {
    let font = theme::bold(ui.ctx(), theme::metrics::FONT_SIZE).unwrap_or_else(theme::body);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::WHITE);
    let width = (galley.size().x + 26.0).max(min_width).round();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(width, CONTROL_H), sense);
    let resp = resp.labeled(egui::WidgetType::Button, label);
    if !ui.is_rect_visible(rect) {
        return resp;
    }
    let p = widgets::unfaded(ui);
    let hovered = enabled && resp.hovered();
    let ink = if default {
        let fill = match (enabled, hovered) {
            (false, _) => WELL_DISABLED,
            (true, true) => OK_HOVER,
            (true, false) => OK_FILL,
        };
        p.rect_filled(rect, CONTROL_H / 2.0, fill);
        if enabled {
            color::ON_ACCENT
        } else {
            TEXT_DISABLED
        }
    } else {
        let border = if hovered {
            BUTTON_BORDER_HOVER
        } else {
            BUTTON_BORDER
        };
        p.rect_stroke(
            rect,
            CONTROL_H / 2.0,
            Stroke::new(2.0, border),
            egui::StrokeKind::Inside,
        );
        match (enabled, hovered) {
            (false, _) => TEXT_DISABLED,
            (true, true) => color::TEXT_STRONG,
            (true, false) => color::TEXT,
        }
    };
    p.galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, ink);
    resp
}

/// AE 26's square-cornered dialog button ("Format Options...", "Edit..."):
/// the dropdown's dark well with the label centered. `width` 0 fits the label.
pub fn button(ui: &mut Ui, label: &str, width: f32) -> egui::Response {
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), theme::body(), color::TEXT);
    let width = if width > 0.0 {
        width
    } else {
        (galley.size().x + 24.0).round()
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(width, CONTROL_H), Sense::click());
    let resp = resp.labeled(egui::WidgetType::Button, label);
    if ui.is_rect_visible(rect) {
        let p = widgets::unfaded(ui);
        let ink = if ui.is_enabled() {
            well(&p, rect, true, resp.hovered(), false)
        } else {
            // AE: only its outline.
            let line = Stroke::new(1.0, WELL_BORDER);
            p.rect_stroke(rect, WELL_RADIUS, line, egui::StrokeKind::Inside);
            TEXT_DISABLED
        };
        p.galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, ink);
    }
    resp
}

/// Paints AE's dark well (dropdowns, square buttons) in `rect`; returns the
/// color for its text.
fn well(p: &egui::Painter, rect: Rect, enabled: bool, hovered: bool, open: bool) -> Color32 {
    let (fill, border) = match (enabled, open, hovered) {
        (false, ..) => (WELL_DISABLED, WELL_DISABLED),
        (true, true, _) => (Color32::BLACK, WELL_OPEN_BORDER),
        (true, false, true) => (WELL_HOVER, WELL_BORDER),
        (true, false, false) => (WELL, WELL_BORDER),
    };
    p.rect_filled(rect, WELL_RADIUS, fill);
    p.rect_stroke(
        rect,
        WELL_RADIUS,
        Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );
    match (enabled, hovered || open) {
        (false, _) => TEXT_DISABLED,
        (true, true) => color::TEXT_STRONG,
        (true, false) => color::TEXT,
    }
}

/// A square button with a chevron that opens a menu (AE: the frame rate
/// presets after the Frame Rate field), named `label` for accessibility.
pub fn chevron_button(ui: &mut Ui, label: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(CONTROL_H), Sense::click());
    let resp = resp.labeled(egui::WidgetType::Button, label);
    if ui.is_rect_visible(rect) {
        let p = widgets::unfaded(ui);
        let ink = well(&p, rect, ui.is_enabled(), resp.hovered(), false);
        chevron(&p, rect.center(), ink);
    }
    resp
}

/// The frame of one cell in a grid of choices (AE: Composition Settings'
/// anchor): the picked cell is lighter. Returns the color to draw in it with.
pub fn cell(p: &egui::Painter, rect: Rect, on: bool, enabled: bool, hovered: bool) -> Color32 {
    if on {
        let fill = if enabled { MENU_BORDER } else { WELL_DISABLED };
        p.rect_filled(rect, WELL_RADIUS, fill);
        let line = Stroke::new(1.0, WELL_OPEN_BORDER);
        p.rect_stroke(rect, WELL_RADIUS, line, egui::StrokeKind::Inside);
        return color::TEXT_STRONG;
    }
    let ink = well(p, rect, true, enabled && hovered, false);
    if enabled { ink } else { TEXT_DISABLED }
}

/// A line across a dialog, `y` its top.
pub fn rule(ui: &Ui, x: egui::Rangef, y: f32) {
    let rect = Rect::from_x_y_ranges(x, y..=y + 2.0);
    ui.painter().rect_filled(rect, 0.0, MENU_HOVER);
}

/// The pass in which Esc closed an open menu of a dialog (see [`keys`]).
fn menu_escape_id() -> Id {
    Id::new("bae_ui.dialog.menu_escape")
}

/// Whether the Esc of this pass closes an open menu of the dialog: it is not one for the dialog.
pub(crate) fn escape_closes_a_menu(ctx: &egui::Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<u64>(menu_escape_id())) == Some(pass)
}

fn enter_id() -> Id {
    Id::new("bae_ui.dialog.enter")
}

/// AE: in a dialog, Enter (and keypad Enter) is always the default button,
/// OK; Space activates the focused control. egui clicks a focused button on
/// Enter too, so unless a text field has the focus (a single-line one commits
/// on Enter, a multi-line one makes a new line), this takes this frame's Enter
/// before the dialog's controls see it, and [`keys`] reports it as OK. Call
/// it before drawing the dialog ([`window`] does); returns whether it took
/// one.
pub fn take_enter(ctx: &egui::Context) -> bool {
    let typing = ctx
        .memory(|m| m.focused())
        .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some());
    if typing {
        return false;
    }
    let taken = ctx.input_mut(|i| {
        let before = i.events.len();
        i.events.retain(|e| {
            !matches!(
                e,
                egui::Event::Key {
                    key: egui::Key::Enter,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.shift
            )
        });
        i.events.len() != before
    });
    if taken {
        let pass = ctx.cumulative_pass_nr();
        ctx.data_mut(|d| d.insert_temp(enter_id(), pass));
    }
    taken
}

/// An Enter [`take_enter`] took in this pass (once: the first dialog that
/// asks gets it).
fn taken_enter(ctx: &egui::Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.remove_temp::<u64>(enter_id())) == Some(pass)
}

/// Enter (OK) and Esc (Cancel) pressed this frame. Enter in a multi-line text
/// field (one that keeps focus after Enter) does not count.
pub fn keys(ctx: &egui::Context, ok_enabled: bool) -> Outcome {
    let (enter, escape) = ctx.input(|i| {
        (
            i.key_pressed(egui::Key::Enter) && !i.modifiers.shift,
            i.key_pressed(egui::Key::Escape),
        )
    });
    let enter = enter || (ok_enabled && taken_enter(ctx));
    // Consume the key so a dialog under this one (the Color Picker over Solid
    // Settings) does not see it too.
    if escape {
        ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if !escape_closes_a_menu(ctx) {
            return Outcome::Cancel;
        }
    }
    // A single-line field gives up focus on Enter; a multi-line one keeps it
    // (Enter is a new line there). Call this after drawing the fields.
    let typing_multiline = ctx
        .memory(|m| m.focused())
        .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some());
    if enter && ok_enabled && !typing_multiline {
        ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        return Outcome::Ok;
    }
    Outcome::None
}

/// Runs `body` with `add` behind a `&mut dyn FnMut`, so the layout code is
/// compiled once for every dialog instead of once per contents closure, and
/// returns `add`'s result (`body` runs it exactly once).
fn with_contents<R>(
    add: impl FnOnce(&mut Ui) -> R,
    body: impl FnOnce(&mut dyn FnMut(&mut Ui)),
) -> R {
    let mut add = Some(add);
    let mut out = None;
    body(&mut |ui| out = add.take().map(|add| add(ui)));
    out.expect("dialog contents run once")
}

/// From here on the `ui`'s rows, dropdowns, numbers and [`name_field`]s are
/// [`CONTROL_H`] high, as in AE's dialogs (a panel's are lower).
pub fn tall(ui: &mut Ui) {
    ui.spacing_mut().interact_size.y = CONTROL_H;
}

/// A text field [`CONTROL_H`] high and `width` wide.
pub fn text_edit(text: &mut String, width: f32) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text)
        .desired_width(width)
        .margin(vec2(8.0, 5.0))
        .text_color(color::TEXT_STRONG)
}

/// A dialog's name field. The first time it is drawn it takes the focus with
/// its text selected, so typing replaces the default name (AE); `focused`
/// remembers that this happened.
pub fn name_field(
    ui: &mut Ui,
    id: Id,
    name: &mut String,
    width: f32,
    label: &str,
    focused: &mut bool,
) -> egui::Response {
    let r = ui
        .add(text_edit(name, width).id(id))
        .labeled(egui::WidgetType::TextEdit, label);
    if !*focused {
        r.request_focus();
        select_all(ui.ctx(), r.id, name);
        *focused = true;
    }
    r
}

/// Selects all of `text` in the text edit `id`.
pub fn select_all(ctx: &egui::Context, id: Id, text: &str) {
    if let Some(mut state) = egui::TextEdit::load_state(ctx, id) {
        let all = egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(text.chars().count()),
        );
        state.cursor.set_char_range(Some(all));
        state.store(ctx, id);
    }
}

/// AE's box that asks for one name (New Workspace, New Brush): the label, the
/// field with its text selected, OK (while `valid`) and Cancel. `error`: why
/// the last OK did not work.
pub fn ask_name(
    ctx: &egui::Context,
    id: Id,
    title: &str,
    label: &str,
    name: &mut String,
    valid: impl FnOnce(&str) -> bool,
    error: Option<&str>,
) -> Outcome {
    let mut focused = was_shown(ctx, id);
    let mut valid = Some(valid);
    let shown = window(ctx, id, title, |ui| {
        tall(ui);
        ui.set_width(ASK_NAME_W);
        ui.horizontal(|ui| {
            ui.label(label);
            let width = ui.available_width();
            name_field(ui, id.with("name"), name, width, label, &mut focused);
        });
        if let Some(error) = error {
            ui.colored_label(ui.visuals().error_fg_color, error);
        }
        let valid = valid.take().is_some_and(|valid| valid(name.trim()));
        buttons(ui, valid)
    });
    match shown {
        Some(outcome) => outcome,
        None if closed_by_title_bar(ctx, id) => Outcome::Cancel,
        None => Outcome::None,
    }
}

/// A box shown while something runs in the background: a spinner and `text`,
/// and Cancel when `cancel`; whether it was cancelled.
pub fn busy(ctx: &egui::Context, id: Id, title: &str, text: &str, cancel: bool) -> bool {
    let shown = window(ctx, id, title, |ui| {
        let cancelled = busy_row(ui, text, cancel);
        cancel && (cancelled || keys(ui.ctx(), false) == Outcome::Cancel)
    });
    shown.unwrap_or(cancel && closed_by_title_bar(ctx, id))
}

/// What [`busy`] shows, for a window that is not modal; whether Cancel was
/// clicked.
pub fn busy_row(ui: &mut Ui, text: &str, cancel: bool) -> bool {
    tall(ui);
    ui.set_width(ASK_NAME_W);
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(text);
    });
    let mut cancelled = false;
    if cancel {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            cancelled = pill(ui, tr("Cancel"), false, true).clicked();
        });
    }
    cancelled
}

/// A label column of fixed width followed by the row's controls, the layout
/// of AE's settings dialogs ("Width: [1920] px").
pub fn row<R>(ui: &mut Ui, label_width: f32, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    with_contents(add, |add| row_dyn(ui, label_width, label, add))
}

fn row_dyn(ui: &mut Ui, label_width: f32, label: &str, add: &mut dyn FnMut(&mut Ui)) {
    let height = ui.spacing().interact_size.y.max(18.0);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(label_width, height), Sense::hover());
        ui.painter().text(
            rect.right_center(),
            egui::Align2::RIGHT_CENTER,
            label,
            theme::body(),
            color::TEXT,
        );
        add(ui);
    });
}

/// One row `height` pt high of controls placed left to right with no gaps
/// between them: AE lays its dialogs out at fixed positions, so place each
/// control with [`at_x`] (and labels with [`label_to`]).
pub fn line<R>(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    with_contents(add, |add| line_dyn(ui, height, add))
}

fn line_dyn(ui: &mut Ui, height: f32, add: &mut dyn FnMut(&mut Ui)) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), height),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.set_min_height(height);
            add(ui);
        },
    );
}

/// Moves a [`line`]'s cursor to `x` pt from the line's left edge (no-op when
/// it is already past it).
pub fn at_x(ui: &mut Ui, x: f32) {
    let dx = ui.max_rect().left() + x - ui.cursor().left();
    if dx > 0.0 {
        ui.add_space(dx);
    }
}

/// A label in a [`line`] ending `right` pt from the line's left edge (AE's
/// right-aligned "Format:" column), greyed in a disabled `ui`.
pub fn label_to(ui: &mut Ui, right: f32, text: &str) -> egui::Response {
    let w = (ui.max_rect().left() + right - ui.cursor().left()).max(0.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 18.0), Sense::hover());
    ui.painter().text(
        rect.right_center(),
        Align2::RIGHT_CENTER,
        text,
        theme::body(),
        color::TEXT,
    );
    resp.labeled(egui::WidgetType::Label, text)
}

/// Width of the widest of `labels`: where a column of right-aligned labels
/// ends ([`label_to`], [`row`]).
pub fn widest(ui: &Ui, labels: &[&str]) -> f32 {
    let width = |label: &&str| {
        let galley = ui
            .painter()
            .layout_no_wrap((*label).to_owned(), theme::body(), color::TEXT);
        galley.size().x
    };
    labels.iter().map(width).fold(0.0, f32::max).ceil()
}

/// A dropdown that only shows `value`, greyed (a setting BAE does not have).
pub fn fixed_dropdown(ui: &mut Ui, id_salt: &str, value: &str, width: f32) -> egui::Response {
    enabled_ui(ui, false, |ui| {
        dropdown(ui, id_salt, &mut 0, &[Choice::Item(value)], width)
    })
}

/// A greyed checkbox showing `on` (a setting BAE does not have).
pub fn fixed_check(ui: &mut Ui, on: bool, label: &str) -> egui::Response {
    enabled_ui(ui, false, |ui| widgets::checkbox(ui, &mut { on }, label))
}

/// `add` in a scope that is greyed and inert unless `enabled`. Unlike
/// `Ui::add_enabled_ui`, a scope inside one already greyed is not faded a
/// second time (AE greys a box's nested controls once).
pub fn enabled_ui<R>(ui: &mut Ui, enabled: bool, add: impl FnOnce(&mut Ui) -> R) -> R {
    with_contents(add, |add| enabled_ui_dyn(ui, enabled, add))
}

fn enabled_ui_dyn(ui: &mut Ui, enabled: bool, add: &mut dyn FnMut(&mut Ui)) {
    ui.scope(|ui| {
        if !enabled && ui.is_enabled() {
            ui.disable();
        }
        add(ui);
    });
}

/// A group box titled with text (AE: "Advanced: Motion Blur", "Color Space"):
/// [`group_box`] with [`GroupTitle::Text`].
pub fn group<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    group_box(ui, GroupTitle::Text(title), add)
}

/// What sits in a [`group_box`]'s top border.
pub enum GroupTitle<'a> {
    /// Nothing: AE still leaves a short gap in the border.
    None,
    /// A label ("Color Space").
    Text(&'a str),
    /// A checkbox ("Video Output", "Resize"); the box's controls are disabled
    /// while it is off.
    Check(&'a str, &'a mut bool),
    /// A checkbox the user cannot change (no setting behind it in BAE),
    /// greyed; the box's controls are enabled while it is on.
    FixedCheck(&'a str, bool),
    /// A [`dropdown`] ("Audio Output Auto"), `width` pt wide.
    Dropdown {
        id_salt: Id,
        selected: &'a mut usize,
        choices: &'a [Choice<'a>],
        width: f32,
    },
}

/// AE 26's group box: a 1 pt #303030 rounded border across the available
/// width, its title set into the top edge, the controls 10 pt inside.
/// Returns `add`'s result.
pub fn group_box<R>(ui: &mut Ui, title: GroupTitle<'_>, add: impl FnOnce(&mut Ui) -> R) -> R {
    with_contents(add, |add| group_box_dyn(ui, title, add))
}

fn group_box_dyn(ui: &mut Ui, title: GroupTitle<'_>, add: &mut dyn FnMut(&mut Ui)) {
    let outer = ui.available_rect_before_wrap();
    let left = outer.left();
    let right = left + ui.available_width();
    // Painted after the title and the controls are laid out, below them.
    let border = ui.painter().add(egui::Shape::Noop);
    let row_h = match title {
        GroupTitle::Dropdown { .. } => CONTROL_H,
        _ => 18.0,
    };
    let title_rect = Rect::from_min_size(
        pos2(left + 10.0, outer.top()),
        vec2(right - left - 20.0, row_h),
    );
    let mut title_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(title_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let (gap, on) = match title {
        GroupTitle::None => ((left + 8.0, left + 19.0), true),
        GroupTitle::Text(text) => {
            let ink = if title_ui.is_enabled() {
                color::TEXT
            } else {
                TEXT_DISABLED
            };
            let r = title_ui.label(egui::RichText::new(text).color(ink)).rect;
            ((left + 6.0, r.right() + 6.0), true)
        }
        GroupTitle::Check(text, on) => {
            title_ui.add_space(1.0);
            let r = widgets::checkbox(&mut title_ui, on, text).rect;
            ((left + 6.0, r.right() + 12.0), *on)
        }
        GroupTitle::FixedCheck(text, on) => {
            title_ui.add_space(1.0);
            if title_ui.is_enabled() {
                title_ui.disable();
            }
            let mut value = on;
            let r = widgets::checkbox(&mut title_ui, &mut value, text).rect;
            ((left + 6.0, r.right() + 12.0), on)
        }
        GroupTitle::Dropdown {
            id_salt,
            selected,
            choices,
            width,
        } => {
            let r = dropdown(&mut title_ui, id_salt, selected, choices, width).rect;
            ((left + 6.0, r.right() + 5.0), true)
        }
    };
    let line_y = outer.top() + row_h / 2.0;
    let content = Rect::from_min_max(
        pos2(left + 10.0, line_y + 19.0),
        pos2(right - 10.0, outer.bottom().max(line_y + 19.0)),
    );
    let mut content_ui = ui.new_child(
        UiBuilder::new()
            .max_rect(content)
            .layout(Layout::top_down(Align::Min)),
    );
    if !on && content_ui.is_enabled() {
        content_ui.disable();
    }
    add(&mut content_ui);
    let bottom = (content_ui.min_rect().bottom() + 9.0).max(line_y + 19.0);
    let frame = Rect::from_min_max(pos2(left, line_y), pos2(right, bottom));
    ui.painter()
        .set(border, group_border(ui.painter(), frame, gap));
    ui.allocate_rect(
        Rect::from_min_max(outer.min, pos2(right, bottom)),
        Sense::hover(),
    );
}

/// AE's box without a title around a few controls (Go to Time): the border of
/// a [`group_box`], the controls 9 pt inside.
pub fn frame<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = egui::Frame::new()
        .stroke(Stroke::new(1.0, GROUP_BORDER))
        .corner_radius(GROUP_RADIUS)
        .inner_margin(8);
    frame
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// The rounded border of `frame` with its top edge open between `gap`'s x.
fn group_border(p: &egui::Painter, frame: Rect, gap: (f32, f32)) -> egui::Shape {
    let px = |v: f32| p.round_to_pixel_center(v);
    let (l, r, t, b) = (
        px(frame.left()),
        px(frame.right()),
        px(frame.top()),
        px(frame.bottom()),
    );
    let rad = GROUP_RADIUS;
    let arc = |c: Pos2, from: f32, pts: &mut Vec<Pos2>| {
        for i in 0..=4 {
            let a = (from + 90.0 * i as f32 / 4.0).to_radians();
            pts.push(c + rad * vec2(a.cos(), a.sin()));
        }
    };
    // Clockwise from the gap's right end back to its left end (y grows down).
    let mut pts = vec![pos2(gap.1.min(r - rad), t)];
    arc(pos2(r - rad, t + rad), -90.0, &mut pts);
    arc(pos2(r - rad, b - rad), 0.0, &mut pts);
    arc(pos2(l + rad, b - rad), 90.0, &mut pts);
    arc(pos2(l + rad, t + rad), 180.0, &mut pts);
    pts.push(pos2(gap.0.max(l + rad), t));
    egui::Shape::line(pts, Stroke::new(1.0, GROUP_BORDER))
}

/// AE 26's dialog tabs ("Main Options", "Color"): plain text, the selected
/// one brighter and underlined. Returns whether the selection changed.
pub fn tabs(ui: &mut Ui, selected: &mut usize, names: &[&str]) -> bool {
    const ROW_H: f32 = 26.0;
    const GAP: f32 = 22.0;
    let mut changed = false;
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), ROW_H),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(7.0);
            for (i, name) in names.iter().enumerate() {
                if i > 0 {
                    ui.add_space(GAP);
                }
                let on = i == *selected;
                let galley =
                    ui.painter()
                        .layout_no_wrap((*name).to_owned(), theme::body(), color::TEXT);
                let (rect, resp) =
                    ui.allocate_exact_size(vec2(galley.size().x, ROW_H), Sense::click());
                let resp = resp.labeled_toggle(egui::WidgetType::SelectableLabel, name, on);
                if resp.clicked() && !on {
                    *selected = i;
                    changed = true;
                }
                let ink = if on || resp.hovered() {
                    color::TAB_ACTIVE
                } else {
                    color::TAB_INACTIVE
                };
                let p = ui.painter();
                let text_top = rect.top() + 11.5 - galley.size().y / 2.0;
                p.galley_with_override_text_color(pos2(rect.left(), text_top), galley, ink);
                if on {
                    p.rect_filled(
                        Rect::from_min_size(
                            pos2(rect.left(), rect.top() + 23.0),
                            vec2(rect.width(), 1.0),
                        ),
                        0.0,
                        color::TAB_ACTIVE,
                    );
                }
            }
        },
    );
    changed
}

/// An entry of a [`dropdown`]'s menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice<'a> {
    /// A selectable entry.
    Item(&'a str),
    /// A greyed entry that cannot be picked (AE: depths an H.264 output
    /// cannot write).
    Disabled(&'a str),
    /// A disabled entry with a reason shown on hover.
    Unavailable(&'a str, &'a str),
    /// A line between groups of entries. Not counted in the index.
    Separator,
}

impl<'a> Choice<'a> {
    /// The entry's label; `None` for a separator.
    pub fn label(&self) -> Option<&'a str> {
        match *self {
            Choice::Item(s) | Choice::Disabled(s) | Choice::Unavailable(s, _) => Some(s),
            Choice::Separator => None,
        }
    }
}

/// AE 26's dialog dropdown: a 24 pt dark well with the value and a chevron;
/// clicking it opens a menu right below, as wide as the field, with a blue
/// check on the current entry, greyed entries and separators. `selected`
/// indexes the entries that are not separators. Marks the response changed
/// when an entry was picked.
pub fn dropdown(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    selected: &mut usize,
    choices: &[Choice<'_>],
    width: f32,
) -> egui::Response {
    dropdown_sized(ui, id_salt, selected, choices, vec2(width, CONTROL_H))
}

/// [`dropdown`] of another height (a panel form's rows are lower than a
/// dialog's).
pub fn dropdown_sized(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    selected: &mut usize,
    choices: &[Choice<'_>],
    size: Vec2,
) -> egui::Response {
    let id = ui.id().with(id_salt);
    choice_dropdown(ui, id, selected, choices, size, false)
}

/// A dropdown that filters its list without changing the original indices.
pub fn searchable_dropdown(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    selected: &mut usize,
    choices: &[Choice<'_>],
    width: f32,
) -> egui::Response {
    let id = ui.id().with(id_salt);
    choice_dropdown(ui, id, selected, choices, vec2(width, CONTROL_H), true)
}

/// What every [`dropdown_sized`] does: one for them all.
fn choice_dropdown(
    ui: &mut Ui,
    id: egui::Id,
    selected: &mut usize,
    choices: &[Choice<'_>],
    size: Vec2,
    searchable: bool,
) -> egui::Response {
    let width = size.x;
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    let current = choices
        .iter()
        .filter_map(Choice::label)
        .nth(*selected)
        .unwrap_or_default();
    resp = resp.labeled_value(egui::WidgetType::ComboBox, current, current);
    let open = egui::Popup::is_id_open(ui.ctx(), id);
    if ui.is_rect_visible(rect) {
        let p = widgets::unfaded(ui);
        let ink = well(&p, rect, ui.is_enabled(), resp.hovered(), open);
        p.with_clip_rect(rect.with_max_x(rect.right() - 24.0)).text(
            pos2(rect.left() + 8.0, rect.center().y),
            Align2::LEFT_CENTER,
            current,
            theme::body(),
            ink,
        );
        let c = pos2(rect.right() - 14.5, rect.center().y);
        chevron(&p, c, ink);
    }
    let mut picked = None;
    let frame = egui::Frame::new()
        .fill(DIALOG_BG)
        .stroke(Stroke::new(1.0, MENU_BORDER))
        .corner_radius(GROUP_RADIUS)
        .inner_margin(egui::Margin::symmetric(0, MENU_PAD as i8));
    crate::native_menu::show_popup(
        egui::Popup::menu(&resp)
            .id(id)
            .gap(6.0)
            .frame(frame)
            .width(width - 2.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside),
        &mut |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let mut filter = String::new();
            // The search field owns Enter while the menu is open. Do not OK the dialog.
            let enter = searchable
                && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
            if searchable {
                let key = id.with("search");
                if open {
                    filter = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_default();
                }
                let field = widgets::search_field(ui, &mut filter, ui.available_width());
                if !open {
                    field.request_focus();
                }
                if !open || field.changed() {
                    ui.data_mut(|d| d.insert_temp(key, filter.clone()));
                }
                filter.make_ascii_lowercase();
            }
            let mut index = 0;
            for choice in choices {
                let Some(label) = choice.label() else {
                    let (r, _) = ui.allocate_exact_size(
                        vec2(ui.available_width(), MENU_SEPARATOR_H),
                        Sense::hover(),
                    );
                    let y = r.center().y.round();
                    ui.painter().rect_filled(
                        Rect::from_min_max(
                            pos2(r.left() + 8.0, y - 1.0),
                            pos2(r.right() - 8.0, y + 1.0),
                        ),
                        0.0,
                        MENU_BORDER,
                    );
                    continue;
                };
                let enabled = matches!(choice, Choice::Item(_));
                let i = index;
                index += 1;
                if !filter.is_empty() && !label.to_ascii_lowercase().contains(&filter) {
                    continue;
                }
                let sense = if enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                };
                let (r, row) =
                    ui.allocate_exact_size(vec2(ui.available_width(), MENU_ROW_H), sense);
                let on = i == *selected;
                let row = if enabled {
                    row.labeled_toggle(egui::WidgetType::SelectableLabel, label, on)
                } else {
                    // A disabled node for accessibility (and the tests).
                    let mut info = egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        false,
                        on,
                        label,
                    );
                    info.enabled = false;
                    row.widget_info(|| info.clone());
                    row
                };
                let p = ui.painter();
                let hovered = enabled && row.hovered();
                if hovered {
                    p.rect_filled(r, 0.0, MENU_HOVER);
                }
                if on {
                    let b = Rect::from_min_size(
                        pos2(r.left() + 8.0, r.center().y - 4.5),
                        vec2(11.0, 9.0),
                    );
                    menu_check(p, b);
                }
                p.text(
                    pos2(r.left() + 25.0, r.center().y),
                    Align2::LEFT_CENTER,
                    label,
                    theme::body(),
                    if hovered {
                        MENU_HOVER_TEXT
                    } else if enabled {
                        MENU_TEXT
                    } else {
                        MENU_DISABLED
                    },
                );
                if enabled && (row.clicked() || (enter && !filter.is_empty() && picked.is_none())) {
                    picked = Some(i);
                }
                if let Choice::Unavailable(_, reason) = choice {
                    row.on_hover_text(*reason);
                }
            }
        },
    );
    if let Some(i) = picked {
        egui::Popup::close_id(ui.ctx(), id);
        if i != *selected {
            *selected = i;
            resp.mark_changed();
        }
    }
    resp
}

/// AE's dropdown chevron: an 8 × 4 pt "v" centered on `c`.
pub(crate) fn chevron(p: &egui::Painter, c: Pos2, ink: Color32) {
    crate::icons::path(
        p,
        vec![
            c + vec2(-4.0, -2.0),
            c + vec2(0.0, 2.0),
            c + vec2(4.0, -2.0),
        ],
        false,
        Stroke::new(1.6, ink),
    );
}

/// The blue check on a dropdown menu's current entry, in `b`.
fn menu_check(p: &egui::Painter, b: Rect) {
    crate::icons::path(
        p,
        vec![
            b.lerp_inside(vec2(0.0, 0.55)),
            b.lerp_inside(vec2(0.35, 0.95)),
            b.lerp_inside(vec2(1.0, 0.05)),
        ],
        false,
        Stroke::new(1.8, MENU_CHECK),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One dialog with a swatch-like button, a dropdown, a number, a
    /// single-line and a multi-line text field.
    struct Form {
        clicked: bool,
        number: f64,
        line: String,
        text: String,
    }

    const CONTROLS: [&str; 5] = ["button", "combo", "number", "line", "text"];

    fn frame(
        ctx: &egui::Context,
        form: &mut Form,
        events: Vec<egui::Event>,
        focus: Option<&str>,
    ) -> Outcome {
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(800.0, 600.0),
            )),
            events,
            ..Default::default()
        };
        let mut outcome = Outcome::None;
        let mut out = ctx.run_ui(raw, |ui| {
            let shown = window(ui.ctx(), Id::new("form"), "Form", |ui| {
                let mut responses = Vec::new();
                let b = ui.button("Swatch");
                form.clicked |= b.clicked();
                responses.push(b);
                let mut sel = 0;
                responses.push(
                    egui::ComboBox::from_id_salt("combo")
                        .selected_text("A")
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut sel, 1, "B");
                        })
                        .response,
                );
                responses.push(ui.add(egui::DragValue::new(&mut form.number)));
                responses.push(ui.text_edit_singleline(&mut form.line));
                responses.push(ui.text_edit_multiline(&mut form.text));
                if let Some(name) = focus {
                    let i = CONTROLS.iter().position(|c| *c == name).unwrap();
                    responses[i].request_focus();
                }
                buttons(ui, true)
            });
            outcome = shown.unwrap_or(Outcome::None);
        });
        out.textures_delta.clear();
        outcome
    }

    fn key(k: egui::Key) -> egui::Event {
        egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }
    }

    /// A floating panel draws its own dialogs in its own window: in the middle of it, whichever
    /// window had them before.
    #[test]
    fn the_window_of_a_dialog_is_known() {
        use crate::testing::{panel_window, pass_with_panel};
        let ctx = crate::testing::ctx_with_fonts();
        let show = |in_main: Option<&str>, in_panel: Option<&str>| {
            let draw = |ui: &mut Ui, title: Option<&str>| {
                let (title, middle) = (title?, ui.max_rect().center());
                let id = Id::new(title);
                window(ui.ctx(), id, title, |ui| ui.label("Comment"));
                let at = ui.ctx().memory(|m| m.area_rect(id))?.center();
                Some(at.distance(middle))
            };
            let from_the_middle = std::cell::Cell::new([None; 2]);
            let note = |i: usize, distance: Option<f32>| {
                let mut both = from_the_middle.get();
                both[i] = distance;
                from_the_middle.set(both);
            };
            for _ in 0..3 {
                let main = |ui: &mut Ui| note(0, draw(ui, in_main));
                pass_with_panel(&ctx, Default::default(), main, |ui| {
                    note(1, draw(ui, in_panel))
                });
            }
            let distances = from_the_middle.get();
            assert!(
                distances.iter().flatten().all(|d| *d < 2.0),
                "{distances:?}"
            );
            open_in(&ctx)
        };
        for _ in 0..5 {
            ctx.run_ui(Default::default(), |_| {})
                .textures_delta
                .clear();
        }
        let (marker, settings) = (Some("Marker"), Some("Settings"));
        let (main, panel) = (egui::ViewportId::ROOT, panel_window());
        assert_eq!(show(None, None), []);
        assert_eq!(show(marker, None), [main]);
        assert_eq!(show(None, marker), [panel]);
        assert_eq!(show(settings, marker), [main, panel]);
        assert_eq!(show(None, marker), [panel]);
        assert_eq!(show(None, None), []);
    }

    /// With a dialog in each of two floating panels only the one drawn last was known: a click in
    /// the other one gave the keyboard to that.
    #[test]
    fn every_window_with_a_dialog_is_known() {
        use crate::testing::{panel_window, pass_with_panel};
        let ctx = crate::testing::ctx_with_fonts();
        for _ in 0..5 {
            ctx.run_ui(Default::default(), |_| {})
                .textures_delta
                .clear();
        }
        let (main, panel) = (egui::ViewportId::ROOT, panel_window());
        let other = egui::ViewportId::from_hash_of("the other panel");
        let draw = |ui: &mut Ui, there: &[egui::ViewportId]| {
            if there.contains(&ui.ctx().viewport_id()) {
                window(ui.ctx(), Id::new("marker"), "Marker", |ui| {
                    ui.label("Comment")
                });
            }
        };
        let open = |there: &[egui::ViewportId]| {
            for _ in 0..3 {
                let main = |ui: &mut Ui| {
                    draw(ui, there);
                    let builder = egui::ViewportBuilder::default();
                    let ctx = ui.ctx().clone();
                    ctx.show_viewport_immediate(other, builder, |ui, _| draw(ui, there));
                };
                pass_with_panel(&ctx, Default::default(), main, |ui| draw(ui, there));
            }
            open_in(&ctx)
        };
        assert_eq!(open(&[panel]), [panel]);
        assert_eq!(open(&[other, panel]), [panel, other], "as they opened");
        assert_eq!(open(&[main, other, panel]), [main, panel, other]);
        assert_eq!(open(&[other]), [other]);
        assert_eq!(open(&[]), []);
    }

    /// Esc closes an open list and then the dialog, in the window of a floating panel as in the
    /// main one.
    #[test]
    fn escape_closes_a_list_before_its_dialog_in_a_floating_window() {
        let ctx = crate::testing::ctx_with_fonts();
        for _ in 0..5 {
            ctx.run_ui(Default::default(), |_| {})
                .textures_delta
                .clear();
        }
        let mut open = Some(egui::SetOpenCommand::Bool(true));
        let mut press = |escape: bool| {
            let events = if escape {
                vec![key(egui::Key::Escape)]
            } else {
                Vec::new()
            };
            let (mut outcome, mut list) = (Outcome::None, false);
            crate::testing::pass_with_panel(
                &ctx,
                [Vec::new(), events],
                |_| {},
                |ui| {
                    let shown = window(ui.ctx(), Id::new("marker"), "Marker", |ui| {
                        let label = ui.button("Label");
                        let popup = egui::Popup::menu(&label).open_memory(open.take());
                        list = popup.show(|ui| ui.label("Red")).is_some();
                        keys(ui.ctx(), true)
                    });
                    outcome = shown.unwrap_or(Outcome::None);
                },
            );
            (outcome, list)
        };
        press(false);
        assert_eq!(press(false), (Outcome::None, true));
        assert_eq!(press(true).0, Outcome::None);
        assert_eq!(press(false), (Outcome::None, false));
        assert_eq!(press(true).0, Outcome::Cancel);
    }

    #[test]
    fn tall_list_keeps_one_pass_and_clickable_rows() {
        use egui_kittest::kittest::Queryable as _;
        #[derive(Default)]
        struct List {
            passes: usize,
            selected: bool,
            accepted: bool,
        }
        let mut h = egui_kittest::Harness::builder()
            .with_size(vec2(740., 410.))
            .build_ui_state(
                |ui, list: &mut List| {
                    if crate::testing::first_pass_installs_fonts(ui.ctx()) {
                        return;
                    }
                    list.passes += 1;
                    window(ui.ctx(), Id::new("list"), "Choose", |ui| {
                        ui.set_width(360.);
                        ui.label("Title");
                        egui::ScrollArea::vertical()
                            .max_height(400.)
                            .show(ui, |ui| {
                                for i in 0..40 {
                                    if ui.button(format!("Item {i}")).clicked() {
                                        list.selected = true;
                                    }
                                }
                            });
                        list.accepted |= button_row(ui, true, "OK", "Cancel") == Outcome::Ok;
                    });
                },
                List::default(),
            );
        h.run_steps(5);
        let before = h.state().passes;
        h.run_steps(10);
        assert_eq!(h.state().passes - before, 10, "unstable dialog layout");
        h.get_by_label("Item 1").click();
        h.run_steps(3);
        assert!(h.state().selected);
        h.get_by_label("OK").click();
        h.run_steps(3);
        assert!(h.state().accepted);
    }

    #[test]
    fn oversized_dialog_keeps_both_buttons_in_the_work_area() {
        use egui_kittest::kittest::Queryable as _;
        for size in [
            vec2(1024., 670.),
            vec2(1366., 670.),
            vec2(1280., 620.),
            vec2(500., 410.),
        ] {
            let work = Rect::from_min_size(Pos2::ZERO, size);
            let mut h = egui_kittest::Harness::builder()
                .with_size(size + vec2(0., 64.))
                .with_pixels_per_point(if size.x == 1280. { 1.5 } else { 1. })
                .build_ui_state(
                    move |ui, clicked: &mut Vec<Outcome>| {
                        set_work_area(ui.ctx(), move || Some(work));
                        if crate::testing::first_pass_installs_fonts(ui.ctx()) {
                            return;
                        }
                        window(
                            ui.ctx(),
                            Id::new("module"),
                            "Output Module Settings",
                            |ui| {
                                ui.set_width(585.);
                                ui.allocate_space(vec2(585., 640.));
                                let outcome = buttons(ui, true);
                                if outcome != Outcome::None {
                                    clicked.push(outcome);
                                }
                            },
                        );
                    },
                    Vec::new(),
                );
            h.run_steps(5);
            let ok = h.get_by_label("OK").rect();
            h.hover_at(work.center());
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0., -240.),
                modifiers: egui::Modifiers::NONE,
                phase: egui::TouchPhase::Move,
            });
            h.run_steps(5);
            assert_eq!(h.get_by_label("OK").rect(), ok);
            for name in ["OK", "Cancel"] {
                let rect = h.get_by_label(name).rect();
                assert!(
                    work.contains_rect(rect),
                    "{name} outside work area: {rect:?} in {work:?}"
                );
                h.get_by_label(name).click();
                h.run_steps(4);
            }
            assert_eq!(h.state(), &[Outcome::Ok, Outcome::Cancel]);
        }
    }

    /// A click outside an open dialog (on the panels or the workspace bar
    /// behind it) does nothing, and the dialog's buttons still work after it:
    /// the blocker that took the click must not end up above the dialog.
    #[test]
    fn clicking_outside_keeps_the_dialog_clickable() {
        let ctx = crate::testing::ctx_with_fonts();
        let ok = std::cell::Cell::new(Rect::NOTHING);
        let behind = std::cell::Cell::new(0);
        let outcome = std::cell::Cell::new(Outcome::None);
        let mut run = |events: Vec<egui::Event>| {
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                // A panel behind the dialog.
                if ui.button("Workspace").clicked() {
                    behind.set(behind.get() + 1);
                }
                window(ui.ctx(), Id::new("modal"), "Modal", |ui| {
                    ui.label("Body");
                    let r = pill(ui, "OK", true, true);
                    ok.set(r.rect);
                    if r.clicked() {
                        outcome.set(Outcome::Ok);
                    }
                });
            });
            out.textures_delta.clear();
        };
        let press = |pos: Pos2, pressed: bool| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let click = |pos: Pos2, run: &mut dyn FnMut(Vec<egui::Event>)| {
            run(vec![egui::Event::PointerMoved(pos)]);
            run(vec![press(pos, true)]);
            run(vec![press(pos, false)]);
            run(Vec::new());
        };
        for _ in 0..3 {
            run(Vec::new());
        }
        // Twice outside: on the panel's button, then on empty space.
        click(pos2(20.0, 10.0), &mut run);
        click(pos2(780.0, 590.0), &mut run);
        let target = ok.get().center();
        click(target, &mut run);
        assert_eq!(
            behind.get(),
            0,
            "a click went through the dialog to the panel"
        );
        assert_eq!(
            outcome.get(),
            Outcome::Ok,
            "OK at {target:?} did not get the click"
        );
    }

    /// A dropdown's menu opens above its dialog, after a click outside too,
    /// and picking an entry selects it (greyed entries count in the index,
    /// separators do not).
    #[test]
    fn dropdown_menu_opens_above_the_dialog() {
        let ctx = crate::testing::ctx_with_fonts();
        ctx.enable_accesskit();
        let selected = std::cell::Cell::new(0usize);
        let mut run = |events: Vec<egui::Event>| {
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                window(ui.ctx(), Id::new("modal"), "Modal", |ui| {
                    let mut i = selected.get();
                    dropdown(
                        ui,
                        "post",
                        &mut i,
                        &[
                            Choice::Item("None"),
                            Choice::Separator,
                            Choice::Disabled("Import"),
                            Choice::Item("Set Proxy"),
                        ],
                        200.0,
                    );
                    selected.set(i);
                });
            });
            out.textures_delta.clear();
            out
        };
        let press = |pos: Pos2, pressed: bool| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        // Where a widget labeled `label` was drawn in the last pass.
        let find = |out: &egui::FullOutput, label: &str| -> Option<Pos2> {
            let update = out.platform_output.accesskit_update.as_ref()?;
            update.nodes.iter().find_map(|(_, n)| {
                (n.label() == Some(label)).then(|| {
                    let b = n.bounds()?;
                    Some(pos2(
                        ((b.x0 + b.x1) / 2.0) as f32,
                        ((b.y0 + b.y1) / 2.0) as f32,
                    ))
                })?
            })
        };
        let click = |pos: Pos2, run: &mut dyn FnMut(Vec<egui::Event>) -> egui::FullOutput| {
            run(vec![egui::Event::PointerMoved(pos)]);
            run(vec![press(pos, true)]);
            run(vec![press(pos, false)]);
            run(Vec::new())
        };
        for _ in 0..3 {
            run(Vec::new());
        }
        click(pos2(780.0, 590.0), &mut run);
        let out = run(Vec::new());
        let field = find(&out, "None").expect("the dropdown");
        click(field, &mut run);
        let out = run(Vec::new());
        let item = find(&out, "Set Proxy").expect("the menu is open");
        click(item, &mut run);
        assert_eq!(selected.get(), 2, "Set Proxy is the third entry");
    }

    /// Esc with a dropdown's menu open closes the menu, not the dialog (AE);
    /// the next Esc cancels.
    #[test]
    fn escape_closes_an_open_menu_first() {
        let ctx = crate::testing::ctx_with_fonts();
        ctx.enable_accesskit();
        let outcome = std::cell::Cell::new(Outcome::None);
        let run = |events: Vec<egui::Event>| {
            let raw = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                window(ui.ctx(), Id::new("modal"), "Modal", |ui| {
                    dropdown(ui, "fmt", &mut 0, &[Choice::Item("H.264")], 200.0);
                    let got = buttons(ui, true);
                    if got != Outcome::None {
                        outcome.set(got);
                    }
                });
            });
            out.textures_delta.clear();
            out
        };
        for _ in 0..3 {
            run(Vec::new());
        }
        let out = run(Vec::new());
        let update = out.platform_output.accesskit_update.expect("accesskit");
        let b = update
            .nodes
            .iter()
            .find_map(|(_, n)| (n.label() == Some("H.264")).then(|| n.bounds()))
            .flatten()
            .expect("the dropdown");
        let field = pos2(((b.x0 + b.x1) / 2.0) as f32, ((b.y0 + b.y1) / 2.0) as f32);
        let press = |pressed| egui::Event::PointerButton {
            pos: field,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        run(vec![egui::Event::PointerMoved(field)]);
        run(vec![press(true)]);
        run(vec![press(false)]);
        run(Vec::new());
        assert!(egui::Popup::is_any_open(&ctx), "the menu opened");
        run(vec![key(egui::Key::Escape)]);
        run(Vec::new());
        assert!(!egui::Popup::is_any_open(&ctx), "Esc closed the menu");
        assert_eq!(outcome.get(), Outcome::None, "the dialog stays open");
        run(vec![key(egui::Key::Escape)]);
        assert_eq!(outcome.get(), Outcome::Cancel);
    }

    /// Issue #205: Enter is OK whatever control has the focus (AE), except in
    /// a multi-line text field; it never activates the focused control.
    #[test]
    fn enter_is_ok_on_every_focused_control_but_multiline_text() {
        for (control, ok) in [
            ("button", true),
            ("combo", true),
            ("number", true),
            ("line", true),
            ("text", false),
        ] {
            let ctx = crate::testing::ctx_with_fonts();
            let mut form = Form {
                clicked: false,
                number: 1.0,
                line: String::new(),
                text: String::new(),
            };
            frame(&ctx, &mut form, Vec::new(), Some(control));
            frame(&ctx, &mut form, Vec::new(), None);
            let got = frame(&ctx, &mut form, vec![key(egui::Key::Enter)], None);
            let want = if ok { Outcome::Ok } else { Outcome::None };
            assert_eq!(got, want, "Enter with {control} focused");
            assert!(!form.clicked, "Enter clicked the focused {control}");
        }
        // Space still activates the focused button.
        let ctx = crate::testing::ctx_with_fonts();
        let mut form = Form {
            clicked: false,
            number: 1.0,
            line: String::new(),
            text: String::new(),
        };
        frame(&ctx, &mut form, Vec::new(), Some("button"));
        frame(&ctx, &mut form, Vec::new(), None);
        let got = frame(&ctx, &mut form, vec![key(egui::Key::Space)], None);
        assert_eq!(got, Outcome::None);
        assert!(form.clicked, "Space did not press the focused button");
    }
}

// ---------------------------------------------------------------- alerts ----

/// The icon at the right of an [`Alert`]'s title (AE 26: an orange warning
/// triangle; errors red, information blue).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertKind {
    Warning,
    Error,
    Info,
}

/// One button of an [`Alert`]. `key`: the mnemonic (AE: S for Save, D for
/// Don't Save), shown as "(S)" after a Chinese label on Windows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlertButton {
    pub label: String,
    pub key: Option<char>,
    /// Enter presses it, and it has the focus ring, until the Tab key goes to another.
    pub default: bool,
    /// Esc presses it.
    pub cancel: bool,
}

impl AlertButton {
    pub fn new(label: &str) -> Self {
        AlertButton {
            label: label.to_owned(),
            key: None,
            default: false,
            cancel: false,
        }
    }

    pub fn key(mut self, key: char) -> Self {
        self.key = Some(key);
        self
    }

    pub fn default(mut self) -> Self {
        self.default = true;
        self
    }

    pub fn cancel(mut self) -> Self {
        self.cancel = true;
        self
    }
}

/// AE 26's alert (the Save changes? box): a dark box with the title (BAE) at
/// the top left and the kind's icon at the right, a rule, the message, and
/// round buttons at the bottom right. `buttons` are given default first and
/// Cancel last (Windows' order: Save, Don't Save, Cancel); macOS shows them
/// the other way round (Cancel, Don't Save, Save), as AE does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alert {
    pub kind: AlertKind,
    pub title: String,
    pub message: String,
    pub buttons: Vec<AlertButton>,
    /// [`Self::read_first`].
    pub read_first: bool,
}

impl Alert {
    /// An alert titled with the app's name.
    pub fn new(kind: AlertKind, message: impl Into<String>, buttons: Vec<AlertButton>) -> Self {
        Alert {
            kind,
            title: "BAE".to_owned(),
            message: message.into(),
            buttons,
            read_first: false,
        }
    }

    /// The common OK-only box for an error or a notice.
    pub fn ok(kind: AlertKind, message: impl Into<String>) -> Self {
        Alert::new(
            kind,
            message,
            vec![AlertButton::new(tr("OK")).default().cancel()],
        )
    }

    /// Keys answer it once somebody can have read it. For one that comes when another dialog has
    /// just closed: a key that was meant for that one is pressed twice, or still held.
    pub fn read_first(mut self, read_first: bool) -> Self {
        self.read_first = read_first;
        self
    }

    /// The buttons left to right on this platform.
    fn order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.buttons.len()).collect();
        if cfg!(target_os = "macos") {
            order.reverse();
        }
        order
    }

    /// The button that has the ring, which Enter presses: the one the Tab key has gone to, or the
    /// default one.
    fn ringed(&self, ctx: &egui::Context, id: Id) -> Option<usize> {
        self.focused(ctx, id)
            .or_else(|| self.buttons.iter().position(|b| b.default))
    }

    fn focused(&self, ctx: &egui::Context, id: Id) -> Option<usize> {
        let focused = ctx.memory(|m| m.focused())?;
        (0..self.buttons.len()).find(|n| id.with(n) == focused)
    }

    /// Drops the keys that were meant for what was there before the alert.
    fn drop_late_keys(&self, ctx: &egui::Context, id: Id) {
        let now = ctx.input(|i| i.time);
        let since = ctx.data_mut(|d| *d.get_temp_mut_or(id, now));
        let is_unread = now - since < ALERT_UNREAD;
        if self.read_first {
            ctx.input_mut(|i| {
                i.events.retain(|event| {
                    let is_late = |repeat| is_unread || repeat;
                    !matches!(event, egui::Event::Key { pressed: true, repeat, .. } if is_late(*repeat))
                });
            });
        }
    }

    /// Tab, Shift+Tab and the arrows go from button to button. (Left to egui, they went through
    /// everything behind the alert too, and nobody saw where they were.)
    fn move_ring(&self, ctx: &egui::Context, id: Id) {
        use egui::{Key, Modifiers};
        let steps = ctx.input_mut(|i| {
            // (Shift first: a key without it is also one with it.)
            [
                (Modifiers::SHIFT, Key::Tab, -1),
                (Modifiers::NONE, Key::Tab, 1),
                (Modifiers::NONE, Key::ArrowLeft, -1),
                (Modifiers::NONE, Key::ArrowUp, -1),
                (Modifiers::NONE, Key::ArrowRight, 1),
                (Modifiers::NONE, Key::ArrowDown, 1),
            ]
            .map(|(with, key, step)| i.count_and_consume_key(with, key) as isize * step)
            .iter()
            .sum::<isize>()
        });
        let order = self.order();
        let from = self.ringed(ctx, id).unwrap_or(0);
        let from = order.iter().position(|n| *n == from).unwrap_or(0);
        let to = (from as isize + steps).rem_euclid(order.len().max(1) as isize);
        ctx.memory_mut(|m| {
            m.move_focus(egui::FocusDirection::None);
            if let Some(to) = order.get(to as usize)
                && steps != 0
            {
                m.request_focus(id.with(to));
            }
        });
    }

    /// The button a key presses: Enter the one with the ring, Space too if
    /// the Tab key put it there, Esc the cancel button, a letter (alone, with
    /// Alt or with Cmd/Ctrl) its mnemonic.
    fn pressed(&self, ctx: &egui::Context, id: Id) -> Option<usize> {
        let (focused, ringed) = (self.focused(ctx, id), self.ringed(ctx, id));
        ctx.input_mut(|i| {
            if i.consume_key(egui::Modifiers::NONE, egui::Key::Enter) {
                return ringed;
            }
            if focused.is_some() && i.consume_key(egui::Modifiers::NONE, egui::Key::Space) {
                return focused;
            }
            if i.consume_key(egui::Modifiers::NONE, egui::Key::Escape) {
                return self.buttons.iter().position(|b| b.cancel);
            }
            for (n, b) in self.buttons.iter().enumerate() {
                let Some(key) = b.key.and_then(|c| egui::Key::from_name(&c.to_string())) else {
                    continue;
                };
                // NONE also matches Alt (egui ignores extra Alt and Shift).
                if [egui::Modifiers::NONE, egui::Modifiers::COMMAND]
                    .iter()
                    .any(|m| i.consume_key(*m, key))
                {
                    return Some(n);
                }
            }
            None
        })
    }
}

/// The message's width (AE fits the box to it): at least this, at most
/// [`ALERT_MAX`] (wrapped beyond).
const ALERT_MIN: f32 = 280.0;
const ALERT_MAX: f32 = 440.0;
const ALERT_PAD: f32 = 32.0;
const ALERT_BUTTON_GAP: f32 = 10.0;
/// For so many seconds nobody can have read an alert ([`Alert::read_first`]).
const ALERT_UNREAD: f64 = 1.0;
const ALERT_RULE: Color32 = Color32::from_rgb(0x4a, 0x4a, 0x4a);
pub(crate) const ALERT_RING: Color32 = Color32::from_rgb(0x37, 0x8e, 0xf0);

/// The label a button shows: Windows adds the mnemonic to a Chinese label
/// ("保存(S)"), as AE does.
fn alert_label(b: &AlertButton) -> String {
    match b.key {
        Some(k) if cfg!(windows) && !b.label.is_ascii() => format!("{}({k})", b.label),
        _ => b.label.clone(),
    }
}

/// Draws `alert` (modal, centred over the window); the index of the button
/// chosen, by click or key, when one was.
pub fn alert(ctx: &egui::Context, id: Id, alert: &Alert) -> Option<usize> {
    alert.drop_late_keys(ctx, id);
    alert.move_ring(ctx, id);
    block_background(ctx, id);
    let mut chosen = alert.pressed(ctx, id);
    let ringed = alert.ringed(ctx, id);
    let frame = egui::Frame::window(&ctx.global_style())
        .fill(DIALOG_BG)
        .stroke(Stroke::new(1.0, color::DIVIDER))
        .corner_radius(CORNER)
        .inner_margin(egui::Margin::symmetric(ALERT_PAD as i8, 28));
    let work = work_area(ctx);
    let shown = egui::Window::new(&alert.title)
        .constrain_to(work)
        .id(id)
        .order(Order::Foreground)
        .frame(frame)
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .movable(false)
        .pivot(Align2::CENTER_CENTER)
        .fixed_pos(work.center())
        .show(ctx, |ui| {
            let body = egui::TextStyle::Body.resolve(ui.style());
            let longest = alert
                .message
                .lines()
                .map(|line| {
                    ui.painter()
                        .layout_no_wrap(line.to_owned(), body.clone(), Color32::WHITE)
                        .size()
                        .x
                })
                .fold(0.0, f32::max);
            let buttons = alert
                .buttons
                .iter()
                .map(|b| alert_button_galley(ui, &alert_label(b)).1)
                .sum::<f32>()
                + ALERT_BUTTON_GAP * alert.buttons.len().saturating_sub(1) as f32;
            let room = work.size() - frame.total_margin().sum();
            ui.set_width(
                longest
                    .clamp(ALERT_MIN, ALERT_MAX)
                    .min(room.x)
                    .max(buttons)
                    .ceil(),
            );
            ui.spacing_mut().item_spacing = vec2(8.0, 0.0);
            // The title and the icon on one line, the rule under them.
            let title_font = theme::bold(ui.ctx(), 17.0).unwrap_or(FontId::proportional(17.0));
            let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
            let p = ui.painter();
            p.text(
                row.left_center(),
                Align2::LEFT_CENTER,
                &alert.title,
                title_font,
                color::TEXT_STRONG,
            );
            let icon =
                Rect::from_center_size(pos2(row.right() - 10.0, row.center().y), Vec2::splat(20.0));
            match alert.kind {
                AlertKind::Warning => {
                    crate::icons::paint(p, icon, crate::icons::Icon::Alert, ALERT_WARNING)
                }
                AlertKind::Error => {
                    crate::icons::paint(p, icon, crate::icons::Icon::Alert, ALERT_ERROR)
                }
                AlertKind::Info => {
                    p.circle_filled(icon.center(), 9.0, ALERT_RING);
                    p.text(
                        icon.center(),
                        Align2::CENTER_CENTER,
                        "i",
                        FontId::proportional(13.0),
                        color::ON_ACCENT,
                    );
                }
            }
            ui.add_space(10.0);
            let (rule, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(rule, 0.0, ALERT_RULE);
            ui.add_space(14.0);
            // Keep the title, rule and buttons outside long alert messages.
            let height = (room.y - 26. - 10. - 1. - 14. - 34. - CONTROL_H).max(0.);
            egui::ScrollArea::vertical()
                .min_scrolled_height(height)
                .max_height(height)
                .show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&alert.message).color(color::TEXT_STRONG),
                        )
                        .wrap(),
                    );
                });
            ui.add_space(34.0);
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), CONTROL_H),
                Layout::right_to_left(Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing = vec2(ALERT_BUTTON_GAP, 0.0);
                    // Right to left: the last button of the platform order first.
                    for n in alert.order().into_iter().rev() {
                        let label = alert_label(&alert.buttons[n]);
                        if alert_button(ui, &label, id.with(n), ringed == Some(n)).clicked() {
                            chosen = Some(n);
                        }
                    }
                },
            );
        });
    if let Some(shown) = shown {
        // The alert is right above its blocker wherever that is, so that goes to the
        // top too: a page opened in the same frame (Home at the start) would cover both.
        let layer = shown.response.layer_id;
        ctx.move_to_top(blocker_layer(id));
        ctx.move_to_top(layer);
        ctx.set_sublayer(blocker_layer(id), layer);
    }
    if chosen.is_some() {
        // The next alert may be under the same id.
        ctx.data_mut(|d| d.remove::<f64>(id));
        if let Some(n) = alert.focused(ctx, id) {
            ctx.memory_mut(|m| m.surrender_focus(id.with(n)));
        }
    }
    chosen
}

/// An alert's round button: outlined, the one Enter presses with AE's blue
/// focus ring around it.
fn alert_button(ui: &mut Ui, label: &str, id: Id, ringed: bool) -> egui::Response {
    let (galley, width) = alert_button_galley(ui, label);
    let (rect, _) = ui.allocate_exact_size(vec2(width, CONTROL_H), Sense::hover());
    let resp = ui.interact(rect, id, Sense::click());
    let resp = resp.labeled(egui::WidgetType::Button, label);
    let p = ui.painter();
    let hovered = resp.hovered();
    let border = if hovered {
        BUTTON_BORDER_HOVER
    } else {
        BUTTON_BORDER
    };
    if ringed {
        p.rect_filled(rect, CONTROL_H / 2.0, Color32::from_rgb(0x3a, 0x3a, 0x3a));
        p.rect_stroke(
            rect.expand(2.0),
            CONTROL_H / 2.0 + 2.0,
            Stroke::new(2.0, ALERT_RING),
            egui::StrokeKind::Inside,
        );
        p.rect_stroke(
            rect,
            CONTROL_H / 2.0,
            Stroke::new(1.5, Color32::WHITE),
            egui::StrokeKind::Inside,
        );
    } else {
        p.rect_stroke(
            rect,
            CONTROL_H / 2.0,
            Stroke::new(2.0, border),
            egui::StrokeKind::Inside,
        );
    }
    let ink = if hovered || ringed {
        color::TEXT_STRONG
    } else {
        color::TEXT
    };
    p.galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, ink);
    resp
}

/// An alert button's label laid out, and the button's width.
fn alert_button_galley(ui: &Ui, label: &str) -> (std::sync::Arc<egui::Galley>, f32) {
    let font = theme::bold(ui.ctx(), theme::metrics::FONT_SIZE).unwrap_or_else(theme::body);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, Color32::WHITE);
    let width = (galley.size().x + 28.0).max(60.0).round();
    (galley, width)
}

#[cfg(test)]
mod alert_tests {
    use super::*;

    fn save_alert() -> Alert {
        Alert::new(
            AlertKind::Warning,
            "Save changes to “Untitled” before closing?",
            vec![
                AlertButton::new("Save").key('S').default(),
                AlertButton::new("Don't Save").key('D'),
                AlertButton::new("Cancel").cancel(),
            ],
        )
    }

    fn run(events: Vec<egui::Event>, alert: &Alert) -> Option<usize> {
        let ctx = crate::testing::ctx_with_fonts();
        let mut got = None;
        for e in [Vec::new(), events] {
            let input = egui::RawInput {
                events: e,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                got = got.or(super::alert(ui.ctx(), Id::new("alert-test"), alert));
            });
            out.textures_delta.clear();
        }
        got
    }

    fn key(k: egui::Key, modifiers: egui::Modifiers) -> egui::Event {
        egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    /// Enter is the default button, Esc Cancel, the mnemonic its button
    /// (alone, with Alt or with Cmd/Ctrl).
    #[test]
    fn keys_choose_like_ae() {
        let a = save_alert();
        assert_eq!(
            run(vec![key(egui::Key::Enter, egui::Modifiers::NONE)], &a),
            Some(0)
        );
        assert_eq!(
            run(vec![key(egui::Key::Escape, egui::Modifiers::NONE)], &a),
            Some(2)
        );
        for m in [
            egui::Modifiers::NONE,
            egui::Modifiers::ALT,
            egui::Modifiers::COMMAND,
        ] {
            assert_eq!(run(vec![key(egui::Key::D, m)], &a), Some(1));
        }
        assert_eq!(
            run(vec![key(egui::Key::X, egui::Modifiers::NONE)], &a),
            None
        );
        assert_eq!(run(Vec::new(), &a), None);
    }

    /// The frames of an alert, one after the other.
    struct Frames {
        ctx: egui::Context,
        time: f64,
        /// A button behind the alert was pressed.
        behind: bool,
    }

    impl Frames {
        fn new(alert: &Alert) -> Self {
            let mut frames = Frames {
                ctx: crate::testing::ctx_with_fonts(),
                time: 0.0,
                behind: false,
            };
            frames.ctx.enable_accesskit();
            // (It comes at once, in its own colours.)
            frames.ctx.all_styles_mut(|s| s.animation_time = 0.0);
            // (Nothing is seen of the very first one: egui measures the box.)
            frames.draw(alert, Vec::new());
            frames
        }

        fn draw(
            &mut self,
            alert: &Alert,
            events: Vec<egui::Event>,
        ) -> (Option<usize>, egui::FullOutput) {
            let input = egui::RawInput {
                events,
                time: Some(self.time),
                ..Default::default()
            };
            let mut chosen = None;
            let mut out = self.ctx.run_ui(input, |ui| {
                // (As the workspace draws them: the alert first.)
                chosen = super::alert(ui.ctx(), Id::new("alert-test"), alert);
                self.behind |= ui.button("behind").clicked();
            });
            out.textures_delta.clear();
            (chosen, out)
        }

        /// The button that a key chooses, pressed (or still held) so many seconds after the last.
        fn press(&mut self, alert: &Alert, after: f64, event: egui::Event) -> Option<usize> {
            self.time += after;
            self.draw(alert, vec![event]).0
        }

        /// The label of the button that has the ring.
        fn ringed(&mut self, alert: &Alert) -> String {
            let (_, out) = self.draw(alert, Vec::new());
            let rings: Vec<Rect> = out
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect) if rect.stroke.color == ALERT_RING => Some(rect.rect),
                    _ => None,
                })
                .collect();
            assert_eq!(rings.len(), 1, "one button has the ring");
            let nodes = out.platform_output.accesskit_update.unwrap().nodes;
            let ringed = nodes.iter().find_map(|(_, node)| {
                let at = node.bounds()?;
                let middle = pos2((at.x0 + at.x1) as f32, (at.y0 + at.y1) as f32) / 2.0;
                let is_button = node.role() == egui::accesskit::Role::Button;
                (is_button && rings[0].contains(middle)).then(|| node.label().unwrap().to_owned())
            });
            ringed.expect("the ring is around a button")
        }
    }

    /// The Tab key goes from button to button as in After Effects, and whoever presses Space or
    /// Enter then has seen which one it is on. Nothing behind the question hears of it.
    #[test]
    fn the_tab_key_moves_the_ring_that_everybody_sees() {
        use egui::{Key, Modifiers};
        let alert = save_alert();
        let order = alert.order();
        for (tab, step) in [
            (key(Key::Tab, Modifiers::NONE), 1),
            (key(Key::Tab, Modifiers::SHIFT), 2),
            (key(Key::ArrowRight, Modifiers::NONE), 1),
            (key(Key::ArrowLeft, Modifiers::NONE), 2),
        ] {
            for (times, answer) in [Key::Space, Key::Enter]
                .into_iter()
                .flat_map(|answer| (0..5).map(move |times| (times, answer)))
            {
                let mut frames = Frames::new(&alert);
                for _ in 0..times {
                    assert_eq!(frames.press(&alert, 0.1, tab.clone()), None);
                }
                let start = order.iter().position(|n| *n == 0).unwrap();
                let there = order[(start + times * step) % 3];
                assert_eq!(frames.ringed(&alert), alert.buttons[there].label);
                let chosen = frames.press(&alert, 0.1, key(answer, Modifiers::NONE));
                // (Space alone answers nothing: it is for the preview.)
                let is_answer = times > 0 || answer == Key::Enter;
                assert_eq!(chosen, is_answer.then_some(there), "{answer:?}, {times}");
                // The next question under the same id begins at its own default button.
                if is_answer {
                    assert_eq!(frames.ringed(&alert), "Save");
                }
                assert!(!frames.behind, "{answer:?} went behind the question");
            }
        }
    }

    /// The save dialog has just closed. A second Return, or the one that is still held, was meant
    /// for that: it does not answer a question that nobody has read.
    #[test]
    fn a_key_that_was_meant_for_the_dialog_before_answers_nothing() {
        use egui::{Key, Modifiers};
        let press = |k| key(k, Modifiers::NONE);
        let release = |k| egui::Event::Key {
            key: k,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        for (k, button) in [(Key::Enter, 0), (Key::D, 1), (Key::Escape, 2)] {
            // One that comes by itself is answered at once.
            let alert = save_alert();
            let mut frames = Frames::new(&alert);
            assert_eq!(frames.press(&alert, 0.1, press(k)), Some(button));
            let alert = save_alert().read_first(true);
            let mut frames = Frames::new(&alert);
            for _twice in 0..2 {
                assert_eq!(frames.press(&alert, 0.3, press(k)), None, "{k:?}");
                for _ in 0..100 {
                    assert_eq!(frames.press(&alert, 0.04, press(k)), None, "held {k:?}");
                }
                assert_eq!(frames.press(&alert, 0.1, release(k)), None);
                assert_eq!(frames.press(&alert, 0.1, press(k)), Some(button), "{k:?}");
                // (The next question may be the answer to this one.)
                frames.press(&alert, 0.0, release(k));
            }
        }
    }

    /// macOS: Cancel, Don't Save, Save left to right; Windows the other way.
    #[test]
    fn button_order_follows_the_platform() {
        let order = save_alert().order();
        if cfg!(target_os = "macos") {
            assert_eq!(order, vec![2, 1, 0]);
        } else {
            assert_eq!(order, vec![0, 1, 2]);
        }
    }
}
