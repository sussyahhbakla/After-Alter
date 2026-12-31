//! The console's settings: its colors and key, where pictures of frames go, what is on the number
//! keys, the favorites and what is not listed. Laid out as FX Console 1.0.7's, in points; nothing
//! counts before OK. What a row says is changed in a small window over it ([`small`]).

mod small;

use bae_ui::keymap::Binding;
use bae_ui::native_menu::{self, Item};
use bae_ui::theme::Face;
use bae_ui::{Accessible as _, Chord, PanelContext, tr};
use egui::{Color32, Id, Key, Order, Rect, Sense, Ui, Vec2, pos2, vec2};
use serde_json::json;

use super::look::{Look, Symbol, centered, letters, scroll_bar, symbol};
use super::{Entry, Kept, Kind, OPEN, Settings, Way};
use small::Small;

const SIZE: Vec2 = vec2(1000.0, 568.0);
const ROW: f32 = 30.0;
/// The keys the menu offers.
const KEYS: [(&str, &str); 4] = [
    ("Ctrl + Space", "Ctrl+Space"),
    ("Shift + Space", "Shift+Space"),
    ("Ctrl + Tab", "Ctrl+Tab"),
    ("Shift + Tab", "Shift+Tab"),
];

pub(super) enum Done {
    Ok,
    Cancel,
}

/// They are open.
pub(super) struct Open {
    /// As they will be.
    pub settings: Settings,
    /// What a small window looks in.
    search: super::Open,
    /// The key it opens with; `None`: not looked for yet.
    key: Option<Chord>,
    key_was: Option<Chord>,
    key_read: bool,
    small: Option<Small>,
    /// It is not drawn yet; how far it was moved.
    small_new: bool,
    small_moved: Vec2,
    offset: [f32; 2],
    at: Option<egui::Pos2>,
    /// What is done after the pass (a file panel cannot open while the window is drawn).
    ask: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Table {
    Numbers,
    Favorites,
    Blacklist,
}

/// What is done with a row.
enum Edit {
    /// It is taken away.
    Remove,
    ClearAlias,
    ClearOverride,
    Small(Small),
}

impl Open {
    pub fn new(settings: Settings, entries: Vec<Entry>) -> Self {
        Open {
            settings,
            search: super::Open::new(Way::Console, entries, true, true, &Kept::default()),
            key: None,
            key_was: None,
            key_read: false,
            small: None,
            small_new: false,
            small_moved: Vec2::ZERO,
            offset: [0.0; 2],
            at: None,
            ask: None,
        }
    }

    /// Whether the next key is for them.
    pub fn asks(&self) -> bool {
        matches!(self.small, Some(Small::Key { .. }))
    }

    /// Asks for the keys that open the console.
    pub fn ask_for_a_key(&mut self) {
        self.open(Small::key(self.key));
    }

    /// Opens a small window.
    fn open(&mut self, small: Small) {
        self.search.text.clear();
        self.search.hits.clear();
        self.search.only = matches!(small, Small::Override(_)).then_some(Kind::Preset);
        (self.small_new, self.small_moved) = (true, Vec2::ZERO);
        self.small = Some(small);
    }

    fn edit(&mut self, (table, i): (Table, usize), edit: Edit) {
        let settings = &mut self.settings;
        match (edit, table) {
            (Edit::Small(small), _) => self.open(small),
            (Edit::Remove, Table::Numbers) => settings.shortcuts[i] = None,
            (Edit::Remove, Table::Favorites) => {
                settings.favorites.remove(i);
            }
            (Edit::Remove, Table::Blacklist) => {
                settings.blacklist.remove(i);
            }
            (Edit::ClearAlias, _) => settings.favorites[i].alias.clear(),
            (Edit::ClearOverride, _) => settings.favorites[i].instead = None,
        }
    }
}

fn id() -> Id {
    Id::new("bae-ui-motion.quick-apply-settings")
}

/// Whether `b` opens the console.
fn opens(b: &Binding) -> bool {
    b.action == OPEN && b.params["console"] == true
}

pub(super) fn show(
    ctx: &egui::Context,
    cx: &mut PanelContext<'_>,
    open: &mut Open,
) -> Option<Done> {
    let look = Look::of(open.settings.light);
    if !std::mem::replace(&mut open.key_read, true) {
        let keymap = cx.keymap.map_or(&[][..], |k| &k.bindings);
        open.key_was = keymap.iter().find(|b| opens(b)).map(|b| b.chord);
        open.key = open.key_was;
    }
    let screen = ctx.content_rect();
    let first = open.at.is_none();
    let at = *open.at.get_or_insert(screen.center() - SIZE / 2.0);
    bae_ui::dialog::block_background(ctx, id());
    let mut done = None;
    let area = egui::Area::new(id())
        .order(Order::Foreground)
        .fade_in(false)
        .constrain(false)
        .fixed_pos(at.max(screen.min).round())
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let (rect, drag) = ui.allocate_exact_size(SIZE, Sense::click_and_drag());
            if drag.dragged() {
                open.at = Some(at + drag.drag_delta());
            }
            done = contents(ui, rect, open, look);
        });
    if first {
        ctx.move_to_top(area.response.layer_id);
    }
    if open.small.is_some() {
        small::show(ctx, open, look);
    } else if !egui::Popup::is_any_open(ctx) {
        ctx.input_mut(|i| {
            let none = egui::Modifiers::NONE;
            if i.consume_key(none, Key::Escape) {
                done = Some(Done::Cancel);
            }
            if i.consume_key(none, Key::Enter) {
                done = Some(Done::Ok);
            }
        });
    }
    if let Some(what) = open.ask.take() {
        cx.invoke_with(OPEN, json!({"settings": what}));
    }
    if matches!(done, Some(Done::Ok)) && open.key != open.key_was {
        let params = json!({
            "action": OPEN,
            "params": {"console": true},
            "key": open.key.map(|c| c.to_string()),
        });
        cx.invoke_with(bae_ui::action::ids::BIND_KEY, params);
    }
    done
}

/// What is drawn with: the window's corner, its painter and colors.
struct Page<'a> {
    p: egui::Painter,
    at: egui::Pos2,
    look: &'a Look,
}

impl<'a> Page<'a> {
    /// The same page, drawn in `ui`.
    fn on(&self, ui: &Ui) -> Page<'a> {
        Page {
            p: ui.painter().clone(),
            ..*self
        }
    }

    fn rect(&self, [x, y, w, h]: [f32; 4]) -> Rect {
        Rect::from_min_size(self.at + vec2(x, y), vec2(w, h))
    }

    fn fill(&self, r: [f32; 4], color: Color32) {
        self.p.rect_filled(self.rect(r), 0.0, color);
    }

    fn label(&self, x: f32, baseline: f32, text: &str) {
        let (at, color) = (self.at + vec2(x, baseline), self.look.label);
        letters(&self.p, at.x, at.y, text, 14.0, color, f32::INFINITY);
    }

    /// The letters of a table's head, and what the lists on the right are called.
    fn head(&self, x: f32, baseline: f32, text: &str) {
        let (at, color) = (self.at + vec2(x, baseline), self.look.text);
        letters(&self.p, at.x, at.y, text, 14.0, color, f32::INFINITY);
    }

    /// What a cell says, `width` of it.
    fn cell(&self, x: f32, y: f32, text: &str, width: f32, on: bool) {
        let at = self.at + vec2(x, y + 17.0);
        let ink = if on { self.look.on } else { self.look.text };
        let p = self
            .p
            .with_clip_rect(self.rect([x, y, width, ROW]).intersect(self.p.clip_rect()));
        letters(&p, at.x, at.y, text, 12.0, ink, f32::INFINITY);
    }

    /// A sign in a row that is `on`; whether it is clicked.
    fn sign(&self, ui: &Ui, r: [f32; 4], which: Symbol, name: &str, on: bool) -> bool {
        let rect = self.rect(r);
        let area = rect.expand2(vec2(4.0, 6.0)).intersect(self.p.clip_rect());
        let key = (which as u8, r[0] as i32, rect.top() as i32);
        let sign = ui
            .interact(area, id().with(key), Sense::click())
            .labeled(egui::WidgetType::Button, name);
        let faint = if which == Symbol::Empty { 0.2 } else { 0.3 };
        let ink = match (on, sign.hovered(), which) {
            (_, true, _) => self.look.on,
            (true, ..) => self.look.on.gamma_multiply(faint),
            (_, _, Symbol::Empty) => self.look.empty,
            _ => self.look.remove,
        };
        let behind = if on { self.look.chosen } else { self.look.well };
        symbol(&self.p, which, rect, ink, behind);
        sign.clicked()
    }

    fn button(&self, ui: &Ui, r: [f32; 4], text: &str, kind: Button) -> bool {
        let rect = self.rect(r);
        let sense = if kind == Button::Off {
            Sense::hover()
        } else {
            Sense::click()
        };
        let button = ui
            .interact(rect, ui.id().with(text), sense)
            .labeled(egui::WidgetType::Button, text);
        let look = self.look;
        let over = button.hovered() && kind != Button::Off;
        let (fill, around, ink) = match kind {
            Button::Main if over => (look.chosen, look.on, look.on),
            Button::Main => (look.chosen, look.ok, look.on.gamma_multiply(0.6)),
            Button::Off => {
                let fill = look.window.lerp_to_gamma(look.chosen, 0.5);
                (fill, fill, look.on.gamma_multiply(0.3))
            }
            _ if over => (look.chosen, look.chosen, look.on),
            Button::Cancel => (look.cancel, look.cancel, look.value),
            Button::Plain => (look.button, look.button, look.value),
        };
        self.p.rect_filled(rect, 0.0, fill);
        let line = egui::Stroke::new(1.0, around);
        self.p
            .rect_stroke(rect, 0.0, line, egui::StrokeKind::Inside);
        centered(
            &self.p,
            rect.center().x,
            rect.top() + 12.0,
            text,
            (Face::Arial, 12.0),
            ink,
        );
        button.clicked()
    }

    /// A box with a mark or without; whether it is clicked. (Its place is in the `ui`, as a
    /// button's: a small window has an OK of its own.)
    fn check(&self, ui: &Ui, x: f32, y: f32, name: &str, on: bool) -> bool {
        let check = self.rect([x, y, 14.0, 14.0]);
        let response = ui
            .interact(
                check.expand(3.0),
                ui.id().with(("check", name)),
                Sense::click(),
            )
            .labeled_toggle(egui::WidgetType::Checkbox, name, on);
        if on {
            self.p.rect_filled(check, 0.0, self.look.check);
            bae_ui::widgets::paint_check(&self.p, check.shrink(2.0), self.look.on);
        } else {
            let [fill, around] = self.look.unmarked;
            let line = egui::Stroke::new(1.0, around);
            self.p
                .rect(check, 0.0, fill, line, egui::StrokeKind::Inside);
        }
        response.clicked()
    }

    /// A field that says `value`, with a menu of `items`, the one that is `on` marked; what is
    /// chosen in it.
    fn menu(
        &self,
        ui: &Ui,
        r: [f32; 4],
        name: &str,
        value: &str,
        items: &[&str],
        on: Option<usize>,
    ) -> Option<usize> {
        let rect = self.rect(r);
        let button = ui
            .interact(rect, id().with(name), Sense::click())
            .labeled(egui::WidgetType::ComboBox, name);
        let over = button.hovered() || egui::Popup::is_id_open(ui.ctx(), id().with((name, "menu")));
        let fill = if over {
            self.look.chosen
        } else {
            self.look.button
        };
        self.p.rect_filled(rect, 0.0, fill);
        let ink = match over {
            true => self.look.typed.gamma_multiply(0.6),
            false => self.look.value,
        };
        let (x, y) = (rect.left() + 5.0, rect.top() + 12.0);
        letters(&self.p, x, y, value, 12.0, ink, r[2] - 26.0);
        let tip = pos2(rect.right() - 12.0, rect.top() + 12.0);
        let points = vec![tip, tip + vec2(-5.0, -5.0), tip + vec2(5.0, -5.0)];
        let stroke = egui::Stroke::NONE;
        self.p
            .add(egui::Shape::convex_polygon(points, self.look.arrow, stroke));
        let lines = || -> Vec<Item> {
            let line =
                |(i, item): (usize, &&str)| Item::tagged(*item, true, "").checked(Some(i) == on);
            items.iter().enumerate().map(line).collect()
        };
        let chosen = native_menu::below(&button, id().with((name, "menu")), lines);
        chosen.map(|path| path[0])
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Button {
    Main,
    /// The same with nothing to do yet.
    Off,
    Plain,
    Cancel,
}

fn contents(ui: &mut Ui, rect: Rect, open: &mut Open, look: &Look) -> Option<Done> {
    let page = Page {
        p: ui.painter().clone(),
        at: rect.min,
        look,
    };
    let mut done = None;
    let p = &page.p;
    p.rect_filled(rect, 0.0, look.window);
    let edge = |color| egui::Stroke::new(1.0, color);
    let inside = egui::StrokeKind::Inside;
    p.rect_stroke(rect, 0.0, edge(look.frame), inside);
    p.rect_stroke(
        page.rect([10.0, 10.0, 480.0, 197.0]),
        0.0,
        edge(look.well),
        inside,
    );
    page.fill([295.0, 31.0, 2.0, 128.0], look.line_between);

    // The console itself.
    page.label(35.0, 44.0, tr("UI Color:"));
    // ("Light" by itself is a layer's.)
    let light = match bae_ui::i18n::lang() {
        bae_ui::Lang::Zh => "浅色",
        bae_ui::Lang::En => "Light",
    };
    let colors = [tr("Dark"), light];
    let color = colors[usize::from(open.settings.light)];
    if let Some(i) = page.menu(
        ui,
        [100.0, 31.0, 168.0, 20.0],
        tr("UI Color:"),
        color,
        &colors,
        Some(usize::from(open.settings.light)),
    ) {
        open.settings.light = i == 1;
    }
    page.label(35.0, 71.0, tr("Shortcut:"));
    let own = |keys: &str| Chord::parse(keys).ok();
    let now = KEYS.iter().position(|(_, keys)| own(keys) == open.key);
    let custom = open.key.map(|k| k.display());
    let shown = match now {
        Some(i) => KEYS[i].0,
        None => custom.as_deref().unwrap_or(tr("None")),
    };
    let mut names: Vec<&str> = KEYS.iter().map(|(name, _)| *name).collect();
    names.push(tr("Custom"));
    if let Some(i) = page.menu(
        ui,
        [100.0, 58.0, 168.0, 20.0],
        tr("Shortcut:"),
        shown,
        &names,
        now.or(custom.is_some().then_some(KEYS.len())),
    ) {
        match KEYS.get(i) {
            Some((_, keys)) => open.key = own(keys),
            None => open.ask_for_a_key(),
        }
    }
    page.label(35.0, 125.0, tr("Save Location:"));
    if page.button(ui, [156.0, 112.0, 112.0, 20.0], tr("Choose"), Button::Plain) {
        open.ask = Some("choose");
    }
    page.label(35.0, 152.0, tr("Thumbnail Cache:"));
    if page.button(ui, [156.0, 139.0, 112.0, 20.0], tr("Clear"), Button::Plain) {
        open.ask = Some("clear");
    }
    page.label(35.0, 179.0, tr("Full Resolution Screenshots:"));
    let full = &mut open.settings.frames.full_resolution;
    if page.check(ui, 254.0, 169.0, tr("Full Resolution Screenshots:"), *full) {
        *full = !*full;
    }

    if page.button(ui, [325.0, 31.0, 140.0, 20.0], tr("OK"), Button::Main) {
        done = Some(Done::Ok);
    }
    if page.button(ui, [325.0, 58.0, 140.0, 20.0], tr("Cancel"), Button::Cancel) {
        done = Some(Done::Cancel);
    }
    if page.button(
        ui,
        [325.0, 112.0, 140.0, 20.0],
        tr("Reset Settings"),
        Button::Plain,
    ) {
        open.settings = Settings::default();
    }
    if page.button(ui, [325.0, 139.0, 65.0, 20.0], tr("Export"), Button::Plain) {
        open.ask = Some("export");
    }
    if page.button(ui, [400.0, 139.0, 65.0, 20.0], tr("Import"), Button::Plain) {
        open.ask = Some("import");
    }

    numbers(ui, &page, open);
    favorites(ui, &page, open);
    blacklist(ui, &page, open);
    let version = format!("v. {}", env!("CARGO_PKG_VERSION"));
    let at = rect.right_top() + vec2(-38.75, 16.0);
    letters(p, at.x, at.y, &version, 9.0, look.version, 37.0);
    done
}

/// The row at `r`, blue while it is pointed at; whether it is, and where it was clicked.
fn row(
    ui: &Ui,
    page: &Page<'_>,
    r: [f32; 4],
    which: (Table, usize),
    name: &str,
) -> (bool, egui::Response) {
    let rect = page.rect(r).intersect(page.p.clip_rect());
    let response = ui
        .interact(rect, id().with(which), Sense::click())
        .labeled(egui::WidgetType::Button, name);
    let on = response.contains_pointer() || response.context_menu_opened();
    if on {
        page.p.rect_filled(rect, 0.0, page.look.chosen);
    }
    (on, response)
}

/// A row's menu, `title` first.
fn menu(
    response: &egui::Response,
    title: &str,
    items: Vec<(&'static str, Edit)>,
    to: &mut Option<Edit>,
) {
    let head = match title.is_empty() {
        true => Vec::new(),
        false => vec![Item::info(title), Item::Separator],
    };
    let above = head.len();
    let lines = || -> Vec<Item> {
        let lines = items
            .iter()
            .map(|(label, _)| Item::tagged(tr(label), true, ""));
        head.into_iter().chain(lines).collect()
    };
    if let Some(path) = native_menu::context(response, lines) {
        *to = items.into_iter().nth(path[0] - above).map(|(_, edit)| edit);
    }
}

/// What the number keys apply.
fn numbers(ui: &Ui, page: &Page<'_>, open: &mut Open) {
    let look = page.look;
    page.label(16.0, 247.0, tr("Shortcuts:"));
    page.fill([10.0, 257.0, 303.0, 31.0], look.table);
    page.head(16.0, 276.0, tr("Name"));
    page.head(219.0, 276.0, tr("Label"));
    page.fill([10.0, 288.0, 303.0, 270.0], look.well);
    let mut edit = None;
    for (n, shortcut) in open.settings.shortcuts.iter().enumerate() {
        let y = 288.0 + n as f32 * ROW;
        let name = tr("Number Key {n}").replace("{n}", &(n + 1).to_string());
        let which = (Table::Numbers, n);
        let (on, response) = row(ui, page, [10.0, y, 303.0, ROW], which, &name);
        let at = page.at + vec2(25.8, y + 17.0);
        let ink = if on { look.on } else { look.text };
        centered(
            &page.p,
            at.x,
            at.y,
            &(n + 1).to_string(),
            (Face::Arial, 12.0),
            ink,
        );
        let mut to = None;
        match shortcut {
            Some(shortcut) => {
                page.cell(45.0, y, &shortcut.item.name, 140.0, on);
                page.cell(217.0, y, &shortcut.label, 94.0, on);
                let label = || Edit::Small(Small::Label(n, shortcut.label.clone()));
                if response.clicked() {
                    to = Some(label());
                }
                let items = vec![("Edit Label", label()), ("Clear", Edit::Remove)];
                menu(&response, &shortcut.item.name, items, &mut to);
                if page.sign(
                    ui,
                    [188.0, y + 8.0, 11.0, 14.0],
                    Symbol::Remove,
                    tr("Clear"),
                    on,
                ) {
                    to = Some(Edit::Remove);
                }
            }
            None => {
                let new = || Edit::Small(Small::Shortcut(n));
                if on {
                    page.cell(45.0, y, &format!("{} +", tr("New")), 140.0, on);
                }
                if response.clicked() {
                    to = Some(new());
                }
                menu(&response, "", vec![("New Shortcut", new())], &mut to);
            }
        }
        edit = to.map(|to| ((Table::Numbers, n), to)).or(edit);
    }
    page.fill([210.0, 257.0, 2.0, 31.0], look.line_head);
    page.fill([39.0, 288.0, 2.0, 270.0], look.line);
    page.fill([210.0, 288.0, 2.0, 270.0], look.line);
    if let Some((which, to)) = edit {
        open.edit(which, to);
    }
}

fn favorites(ui: &mut Ui, page: &Page<'_>, open: &mut Open) {
    let look = page.look;
    page.head(516.0, 21.0, tr("Favorites:"));
    page.fill([510.0, 31.0, 480.0, 31.0], look.table);
    page.head(516.0, 50.0, tr("Name"));
    page.head(725.0, 50.0, tr("Alias"));
    page.head(827.0, 50.0, tr("Override"));
    page.fill([510.0, 62.0, 462.0, 496.0], look.well);
    let list = page.rect([510.0, 62.0, 462.0, 496.0]);
    let full = open.settings.favorites.len() as f32 * ROW;
    scroll(ui, page, list, full, &mut open.offset[0]);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list));
    child.set_clip_rect(list);
    let inner = page.on(&child);
    let mut edit = None;
    for (i, favorite) in open.settings.favorites.iter().enumerate() {
        let y = 62.0 + i as f32 * ROW - open.offset[0];
        if y + ROW < 62.0 || y > 558.0 {
            continue;
        }
        let which = (Table::Favorites, i);
        let (on, response) = row(
            &child,
            &inner,
            [510.0, y, 462.0, ROW],
            which,
            &favorite.item.name,
        );
        inner.cell(515.0, y, &favorite.item.name, 176.0, on);
        inner.cell(724.0, y, &favorite.alias, 68.0, on);
        let instead = favorite.instead.as_ref();
        inner.cell(825.0, y, instead.map_or("", |i| &i.name), 118.0, on);
        let alias = || Edit::Small(Small::Alias(i, favorite.alias.clone()));
        let mut to = None;
        let over = |at: egui::Pos2| at.x > page.at.x + 820.0;
        if response.clicked() {
            to = Some(match response.interact_pointer_pos().is_some_and(over) {
                true => Edit::Small(Small::Override(i)),
                false => alias(),
            });
        }
        let mut items = vec![("Remove Favorite", Edit::Remove)];
        match favorite.alias.is_empty() {
            true => items.push(("Add Alias", alias())),
            false => items.extend([("Edit Alias", alias()), ("Clear Alias", Edit::ClearAlias)]),
        }
        if instead.is_some() {
            items.push(("Clear Override", Edit::ClearOverride));
        }
        menu(&response, &favorite.item.name, items, &mut to);
        let name = tr("Remove Favorite");
        if inner.sign(
            &child,
            [694.0, y + 8.0, 11.0, 14.0],
            Symbol::Remove,
            name,
            on,
        ) {
            to = Some(Edit::Remove);
        }
        let empty = |x: f32, name| {
            let at = [x, y + 7.0, 16.0, 16.0];
            inner.sign(&child, at, Symbol::Empty, tr(name), on)
        };
        if !favorite.alias.is_empty() && empty(795.0, "Clear Alias") {
            to = Some(Edit::ClearAlias);
        }
        if instead.is_some() && empty(947.0, "Clear Override") {
            to = Some(Edit::ClearOverride);
        }
        edit = to.map(|to| (which, to)).or(edit);
    }
    for (y, h, color) in [(31.0, 31.0, look.line_head), (62.0, 496.0, look.line)] {
        page.fill([717.0, y, 2.0, h], color);
        page.fill([819.0, y, 2.0, h], color);
    }
    if let Some((which, to)) = edit {
        open.edit(which, to);
    }
}

fn blacklist(ui: &mut Ui, page: &Page<'_>, open: &mut Open) {
    page.head(329.75, 247.0, tr("Blacklist:"));
    let list = page.rect([324.0, 257.0, 148.0, 301.0]);
    page.p.rect_filled(list, 0.0, page.look.well);
    let full = open.settings.blacklist.len() as f32 * ROW;
    scroll(ui, page, list, full, &mut open.offset[1]);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list));
    child.set_clip_rect(list);
    let inner = page.on(&child);
    let mut edit = None;
    for (i, item) in open.settings.blacklist.iter().enumerate() {
        let y = 257.0 + i as f32 * ROW - open.offset[1];
        if y + ROW < 257.0 || y > 558.0 {
            continue;
        }
        let which = (Table::Blacklist, i);
        let (on, response) = row(&child, &inner, [324.0, y, 148.0, ROW], which, &item.name);
        inner.cell(329.0, y, &item.name, 113.0, on);
        let mut to = None;
        menu(
            &response,
            &item.name,
            vec![("Remove", Edit::Remove)],
            &mut to,
        );
        let at = [449.0, y + 8.0, 11.0, 14.0];
        if inner.sign(&child, at, Symbol::Remove, tr("Remove"), on) {
            to = Some(Edit::Remove);
        }
        edit = to.map(|to| (which, to)).or(edit);
    }
    if let Some((which, to)) = edit {
        open.edit(which, to);
    }
}

/// The wheel over a list, and the bar beside it when it is longer than its place.
fn scroll(ui: &Ui, page: &Page<'_>, list: Rect, full: f32, offset: &mut f32) {
    if ui.rect_contains_pointer(list) {
        *offset -= ui.input(|i| i.smooth_scroll_delta().y);
    }
    if full > list.height() {
        let track = Rect::from_min_max(pos2(list.right(), list.top()), list.max + vec2(18.0, 0.0));
        let key = id().with(("scroll", list.left() as i32));
        scroll_bar(ui, key, track, [full, list.height()], offset, page.look);
    }
    *offset = offset.clamp(0.0, (full - list.height()).max(0.0)).round();
}

pub(super) const ZH: &[(&str, &str)] = &[
    ("UI Color:", "界面颜色:"),
    ("Dark", "深色"),
    ("Shortcut:", "快捷键:"),
    ("Custom", "自定义"),
    ("Save Location:", "保存位置:"),
    ("Choose", "选择"),
    ("Thumbnail Cache:", "缩略图缓存:"),
    ("Full Resolution Screenshots:", "完整分辨率截图:"),
    ("Reset Settings", "重置设置"),
    ("Export", "导出"),
    ("Import", "导入"),
    ("Shortcuts:", "数字键:"),
    ("Label", "标签"),
    ("Number Key {n}", "数字键 {n}"),
    ("Blacklist:", "黑名单:"),
    ("Favorites:", "收藏:"),
    ("Alias", "别名"),
    ("Override", "改用"),
    ("Edit Label", "修改标签"),
    ("New Shortcut", "新建快捷键"),
    ("Remove Favorite", "移出收藏"),
    ("Add Alias", "添加别名"),
    ("Edit Alias", "修改别名"),
    ("Clear Alias", "清除别名"),
    ("Clear Override", "清除改用"),
    ("Set Override", "设置改用"),
    ("Set Shortcut", "设置快捷键"),
    ("Set Label for {name}", "设置“{name}”的标签"),
    ("Custom Shortcut Key", "自定义快捷键"),
    (
        "Note: Some shortcuts may be taken already.",
        "注意：有些快捷键可能已被别的命令占用。",
    ),
];
