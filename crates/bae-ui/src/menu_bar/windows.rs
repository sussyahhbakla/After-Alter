//! Menus in windows of their own, for the popups that do not fit in a floating panel's window
//! ([`crate::native_menu`]), where the system shows no menus for a program: on X11. They lie over
//! all other windows and are as high as the screen lets them be, as the system's are elsewhere.
//!
//! The shell opens a menu ([`MenuWindows::open`]), has it drawn in the main window's pass
//! ([`MenuWindows::show`]), gives it the keys while it is open and closes it when a button goes
//! down elsewhere. The panel keeps the keyboard.

use egui::{Id, Key, Pos2, StrokeKind, ViewportBuilder, ViewportId};

use super::*;
use crate::action::Invocation;
use crate::native_menu::{self, Item, Request};

/// The menu that is open, if one is.
#[derive(Default)]
pub struct MenuWindows {
    open: Option<Open>,
}

struct Open {
    /// Sets its windows apart from those of the menu before.
    serial: u64,
    owner: Id,
    /// The window its popup is in, and the button or the point there that it was asked for at.
    viewport: ViewportId,
    beside: Rect,
    lines: Vec<Line>,
    place: Place,
    by_pointer: bool,
    /// The window of each level and where it was on the desktop, the outermost first.
    windows: Vec<(ViewportId, Rect)>,
}

impl MenuWindows {
    /// The popup whose menu is open, and its window.
    pub fn owner(&self) -> Option<(Id, ViewportId)> {
        self.open.as_ref().map(|open| (open.owner, open.viewport))
    }

    /// Whether `viewport` is a window of the open menu.
    pub fn has(&self, viewport: ViewportId) -> bool {
        let windows = self.open.iter().flat_map(|open| &open.windows);
        windows.into_iter().any(|(id, _)| *id == viewport)
    }

    /// Opens the menu of `request`; `keys` knows the shortcut of a command, as it is shown.
    pub fn open(
        &mut self,
        ctx: &Context,
        request: Request,
        keys: &dyn Fn(&Invocation) -> Option<String>,
    ) {
        self.close(ctx);
        self.open = Some(Open {
            serial: ctx.cumulative_pass_nr_for(request.viewport),
            owner: request.owner,
            viewport: request.viewport,
            // (Beside the pointer is beside the pixel it is on.)
            beside: (request.button).unwrap_or(Rect::from_min_size(request.at, vec2(1.0, 0.0))),
            lines: lines(&request.items, "", keys),
            place: Place::default(),
            by_pointer: true,
            windows: Vec::new(),
        });
        ctx.request_repaint();
    }

    /// Closes it without a choice.
    pub fn close(&mut self, ctx: &Context) {
        if let Some(open) = self.open.take() {
            open.hand_back(ctx, None);
        }
    }

    /// Draws the open menu; in the main window's pass, after the panels.
    pub fn show(&mut self, ui: &Ui) {
        let Some(mut open) = self.open.take() else {
            return;
        };
        if !native_menu::is_waiting(ui.ctx(), open.owner) {
            // (Its windows close as nobody shows them any more.)
            ui.ctx().request_repaint();
            return;
        }
        match open.draw(ui) {
            Some(chosen) => open.hand_back(ui.ctx(), Some(&chosen)),
            None => self.open = Some(open),
        }
    }

    /// A key went down while it is open: it is the menu's.
    pub fn key(&mut self, ctx: &Context, key: Key) {
        let Some(mut open) = self.open.take() else {
            return;
        };
        open.by_pointer = false;
        match open.place.key(&open.lines, key) {
            Step::Stay => self.open = Some(open),
            Step::Close => open.hand_back(ctx, None),
            Step::Choose(line) => open.hand_back(ctx, Some(&line)),
        }
        ctx.request_repaint();
    }
}

impl Open {
    /// Tells the popup which line was chosen ([`lines`] named it).
    fn hand_back(self, ctx: &Context, line: Option<&str>) {
        let path = line.map(|line| line.split('.').filter_map(|i| i.parse().ok()).collect());
        native_menu::deliver(ctx, self.owner, path);
        ctx.request_repaint_of(self.viewport);
        ctx.request_repaint();
    }

    /// A window for each open level; the line that was chosen.
    fn draw(&mut self, ui: &Ui) -> Option<String> {
        let ctx = ui.ctx();
        // Points of these windows, as of the popup's, on the desktop.
        let scale = crate::dock::point_on_desktop(ctx, self.viewport);
        let on_desktop = |r: Rect, window: Rect| (r * scale).translate(window.min.to_vec2());
        let popup_in = ctx.input_for(self.viewport, |i| i.viewport().inner_rect);
        let mut beside = on_desktop(self.beside, popup_in.unwrap_or(Rect::ZERO));
        let screen = crate::dock::screen_at(ctx, beside.center()).unwrap_or(Rect::EVERYTHING);
        let margin = Frame::menu(ui.style()).total_margin();
        let before = std::mem::take(&mut self.windows);
        let mut drawn = Drawn {
            place: &mut self.place,
            by_pointer: self.by_pointer,
            pointer_on: false,
            dragged: false,
            letters: false,
            before: Vec::new(),
            submenus: Vec::new(),
            in_windows: true,
            opened: None,
            chosen: None,
        };
        let mut lines = self.lines.as_slice();
        for level in 0.. {
            let size = vec2(width_of(ui, lines), height_of(ui, lines)) + margin.sum();
            let window = placed(beside, level > 0, size.ceil() * scale, screen);
            // Its submenu's, where the pointer may be on its way to.
            drawn.before = vec![Rect::NOTHING; level];
            let submenu = before.get(level + 1);
            drawn.before.extend(submenu.map(|(_, submenu)| {
                let here = |p: Pos2| ((p - window.min) / scale).to_pos2();
                Rect::from_min_max(here(submenu.min), here(submenu.max))
            }));
            let lit = &drawn.place.lit[..level.min(drawn.place.lit.len())];
            let id = ViewportId::from_hash_of(("bae.menu", self.serial, lit));
            let builder = ViewportBuilder::default()
                .with_title("BAE")
                .with_position(window.min)
                .with_inner_size(window.size() / scale)
                .with_decorations(false)
                .with_resizable(false)
                .with_active(false)
                .with_taskbar(false)
                .with_override_redirect(true);
            ctx.show_viewport_immediate(id, builder, |ui, _| drawn.window(ui, lines, level));
            self.windows.push((id, window));
            let Some(line) = drawn.opened.take() else {
                break;
            };
            // Its first line is as high as this one.
            beside = on_desktop(line.expand2(margin.sum() / 2.0), window);
            let opened = drawn.place.lit.get(level).and_then(|i| lines.get(*i));
            let Some(Line::Submenu { lines: inner, .. }) = opened else {
                break;
            };
            lines = inner;
        }
        let Drawn {
            by_pointer,
            pointer_on,
            chosen,
            ..
        } = drawn;
        self.by_pointer = by_pointer;
        if by_pointer && !pointer_on {
            self.place.lit.truncate(self.place.open);
        }
        chosen
    }
}

impl Drawn<'_> {
    /// The menu of `level`, filling the window of `ui`.
    fn window(&mut self, ui: &mut Ui, lines: &[Line], level: usize) {
        let (moved, on) = ui.input(|i| (i.pointer.delta() != Vec2::ZERO, i.pointer.has_pointer()));
        self.by_pointer |= moved;
        self.pointer_on |= on;
        menu_style(ui.style_mut());
        let frame = Frame::menu(ui.style());
        let all = ui.max_rect();
        let edge = StrokeKind::Inside;
        ui.painter().rect(all, 0.0, frame.fill, frame.stroke, edge);
        let inside = UiBuilder::new()
            .max_rect(all - frame.total_margin())
            .layout(Layout::top_down_justified(Align::Min));
        self.level(&mut ui.new_child(inside), lines, level, all.height());
    }
}

/// Where a menu of `size` goes on `screen`: below the button or point `beside`, or above it where
/// that has the room. A submenu goes beside its line, and so does a menu that has room neither
/// below nor above: over its button the next click would choose a line.
fn placed(beside: Rect, submenu: bool, size: Vec2, screen: Rect) -> Rect {
    let above = beside.top() - size.y;
    let (mut min, other_side) = if !submenu && beside.bottom() + size.y <= screen.bottom() {
        (beside.left_bottom(), beside.right() - size.x)
    } else if !submenu && above >= screen.top() {
        (pos2(beside.left(), above), beside.right() - size.x)
    } else {
        (beside.right_top(), beside.left() - size.x)
    };
    if min.x + size.x > screen.right() && other_side >= screen.left() {
        min.x = other_side;
    }
    let size = size.min(screen.size());
    // (Not `clamp`: rounded, the one end may lie before the other.)
    Rect::from_min_size(min.min(screen.max - size).max(screen.min), size)
}

/// `items` as lines, each known by its place: `2.5` is line 5 of line 2's submenu.
fn lines(items: &[Item], above: &str, keys: &dyn Fn(&Invocation) -> Option<String>) -> Vec<Line> {
    // (A single & marks a letter.)
    let text = |label: &str| label.replace('&', "&&");
    let line = |(i, item): (usize, &Item)| match item {
        Item::Separator => Line::Separator,
        Item::Submenu {
            label,
            enabled,
            items,
        } => Line::Submenu {
            text: text(label),
            enabled: *enabled,
            lines: lines(items, &format!("{above}{i}."), keys),
        },
        Item::Action {
            label,
            enabled,
            checked,
            invocation,
            ..
        } => Line::Item {
            id: format!("{above}{i}"),
            text: text(label),
            enabled: *enabled,
            checked: *checked,
            keys: invocation.as_ref().and_then(keys),
        },
    };
    items.iter().enumerate().map(line).collect()
}

/// What a key does to an open menu.
#[derive(Debug, PartialEq)]
enum Step {
    Stay,
    Close,
    /// The line with this [`Line::Item::id`].
    Choose(String),
}

/// Whether the keys go to `line`.
fn can_be_lit(line: &Line) -> bool {
    match line {
        Line::Separator => false,
        Line::Item { enabled, .. } | Line::Submenu { enabled, .. } => *enabled,
    }
}

impl Place {
    /// `key` in the menu of `lines`: the arrows, Home and End light a line, as does a letter it
    /// begins with; Enter chooses it; the arrow to the right opens a submenu; the one to the left
    /// closes it, and so does Escape.
    fn key(&mut self, lines: &[Line], key: Key) -> Step {
        let mut lines = lines;
        let level = self.lit.len().saturating_sub(1);
        for i in &self.lit[..level] {
            let Some(Line::Submenu { lines: inner, .. }) = lines.get(*i) else {
                return Step::Close;
            };
            lines = inner;
        }
        let lit = self.lit.get(level).copied();
        let count = lines.len();
        let below = lit.map_or(0, |i| i + 1);
        let can = |i: &usize| can_be_lit(&lines[*i]);
        let next = match key {
            Key::ArrowDown => (0..count).map(|n| (below + n) % count).find(can),
            Key::ArrowUp => {
                let from = lit.unwrap_or(0) + count;
                (1..=count).map(|n| (from - n) % count).find(can)
            }
            Key::Home => (0..count).find(can),
            Key::End => (0..count).rev().find(can),
            Key::ArrowLeft | Key::Escape if self.open > 0 => {
                self.open -= 1;
                self.lit.truncate(self.open + 1);
                return Step::Stay;
            }
            Key::Escape => return Step::Close,
            Key::ArrowRight | Key::Enter | Key::Space => match lit.and_then(|i| lines.get(i)) {
                Some(Line::Submenu { lines, .. }) => {
                    self.open = level + 1;
                    self.lit.extend(lines.iter().position(can_be_lit));
                    return Step::Stay;
                }
                Some(Line::Item { id, .. }) if key != Key::ArrowRight => {
                    return Step::Choose(id.clone());
                }
                _ => None,
            },
            key => {
                let begins = |i: &usize| match &lines[*i] {
                    Line::Separator => false,
                    Line::Item { text, .. } | Line::Submenu { text, .. } => {
                        let first = text.trim_start().chars().next();
                        first.is_some_and(|c| c.to_uppercase().eq(key.name().chars()))
                    }
                };
                let from_here = (0..count).map(|n| (below + n) % count);
                from_here.filter(can).find(begins)
            }
        };
        if let Some(next) = next {
            self.lit.truncate(level);
            self.lit.push(next);
            self.open = level;
        }
        Step::Stay
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;

    use egui::{Event, Modifiers, PointerButton, RawInput, ViewportInfo};

    use super::*;
    use crate::native_menu::Outcome;

    /// A line of a window as a screen reader gets it: its label and its place there.
    type Drawn = (String, Rect);

    thread_local! {
        /// The windows of the last pass, each with its place on the desktop and its lines.
        static SHOWN: RefCell<Vec<(ViewportId, Rect, Vec<Drawn>)>> = RefCell::default();
        static EVENTS: RefCell<HashMap<ViewportId, Vec<Event>>> = RefCell::default();
    }

    const SCREEN: Rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(1600.0, 1000.0));
    const PANEL: Rect = Rect::from_min_max(pos2(500.0, 300.0), pos2(700.0, 400.0));

    fn panel() -> ViewportId {
        ViewportId::from_hash_of("panel")
    }

    /// The main window, a small floating panel, and the menu of a popup in that one.
    struct Desktop {
        ctx: Context,
        menu: MenuWindows,
        panel: Rect,
        items: Vec<Item>,
        popup: bool,
        outcome: Option<Outcome>,
        time: f64,
    }

    impl Desktop {
        fn new(items: Vec<Item>) -> Self {
            let ctx = crate::testing::ctx_with_fonts();
            ctx.enable_accesskit();
            ctx.set_embed_viewports(false);
            native_menu::shown_in_floating_windows(&ctx);
            crate::dock::set_screens(&ctx, vec![SCREEN]);
            Context::set_immediate_viewport_renderer(|ctx, viewport| {
                let (id, builder) = (viewport.ids.this, viewport.builder);
                let mut draw = viewport.viewport_ui_cb;
                let size = builder.inner_size.unwrap();
                let place = Rect::from_min_size(builder.position.unwrap(), size);
                let own = ViewportInfo {
                    inner_rect: Some(place),
                    ..Default::default()
                };
                let input = RawInput {
                    viewport_id: id,
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                    viewports: [(ViewportId::ROOT, ViewportInfo::default()), (id, own)]
                        .into_iter()
                        .collect(),
                    events: EVENTS
                        .with_borrow_mut(|e| e.remove(&id))
                        .unwrap_or_default(),
                    ..Default::default()
                };
                let mut out = ctx.run_ui(input, |ui| draw(ui));
                out.textures_delta.clear();
                let nodes = out.platform_output.accesskit_update.unwrap().nodes;
                let line = |n: &egui::accesskit::Node| {
                    let b = n.bounds()?;
                    let min = pos2(b.x0 as f32, b.y0 as f32);
                    let max = pos2(b.x1 as f32, b.y1 as f32);
                    Some((n.label()?.to_owned(), Rect::from_min_max(min, max)))
                };
                let lines = nodes.iter().filter_map(|(_, n)| line(n)).collect();
                SHOWN.with_borrow_mut(|s| s.push((id, place, lines)));
            });
            let mut desktop = Self {
                ctx,
                menu: MenuWindows::default(),
                panel: PANEL,
                items,
                popup: true,
                outcome: None,
                time: 0.0,
            };
            for _ in 0..3 {
                desktop.frame();
            }
            desktop
        }

        fn frame(&mut self) {
            SHOWN.take();
            self.time += 0.1;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))),
                time: Some(self.time),
                ..Default::default()
            };
            let (menu, items, popup) = (&mut self.menu, &self.items, &mut self.popup);
            let (outcome, place) = (&mut self.outcome, self.panel);
            let mut out = self.ctx.run_ui(input, |ui| {
                let builder = ViewportBuilder::default()
                    .with_position(place.min)
                    .with_inner_size(place.size());
                ui.ctx().show_viewport_immediate(panel(), builder, |ui, _| {
                    if !*popup {
                        return;
                    }
                    let area = egui::Area::new(Id::new("popup")).show(ui.ctx(), |ui| {
                        let at = pos2(20.0, 30.0);
                        let owner = Id::new("owner");
                        native_menu::instead_of_popup(ui, owner, at, || items.clone())
                    });
                    *popup = area.inner == Outcome::Waiting;
                    *outcome = Some(area.inner);
                });
                menu.show(ui);
            });
            out.textures_delta.clear();
            for request in native_menu::take_requests(&self.ctx) {
                let keys = |_: &Invocation| Some("Ctrl+K".to_owned());
                self.menu.open(&self.ctx, request, &keys);
            }
        }

        /// The places of the menu's windows on the desktop.
        fn windows(&self) -> Vec<Rect> {
            let menus = |s: &Vec<(ViewportId, Rect, Vec<Drawn>)>| {
                let menus = s.iter().filter(|(id, ..)| *id != panel());
                menus.map(|(_, place, _)| *place).collect()
            };
            SHOWN.with_borrow(menus)
        }

        /// The window with the line `label`, and the middle of that.
        fn line(&self, label: &str) -> (ViewportId, Pos2) {
            SHOWN.with_borrow(|shown| {
                for (id, _, lines) in shown {
                    if let Some((_, place)) = lines.iter().find(|(l, _)| l == label) {
                        return (*id, place.center());
                    }
                }
                panic!("no {label} in {shown:?}");
            })
        }

        fn point(&mut self, label: &str) {
            let (id, at) = self.line(label);
            for at in [at - vec2(1.0, 0.0), at] {
                let moved = vec![Event::PointerMoved(at)];
                EVENTS.with_borrow_mut(|e| e.insert(id, moved));
                self.frame();
            }
            self.frame();
        }

        fn click(&mut self, label: &str) {
            self.point(label);
            let (id, at) = self.line(label);
            for pressed in [true, false] {
                let button = Event::PointerButton {
                    pos: at,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                EVENTS.with_borrow_mut(|e| e.insert(id, vec![button]));
                self.frame();
            }
            self.frame();
        }

        fn keys(&mut self, keys: &[Key]) {
            for key in keys {
                self.menu.key(&self.ctx, *key);
                self.frame();
            }
            self.frame();
        }

        /// The tag of the line the popup was told of.
        fn chosen(&self) -> Option<&str> {
            match self.outcome.as_ref()? {
                Outcome::Chosen(chosen) => chosen.tag.as_deref(),
                _ => None,
            }
        }
    }

    /// Thirty lines, the third greyed, then a separator and a submenu.
    fn items() -> Vec<Item> {
        let line = |i: usize| Item::tagged(format!("Line {i}"), i != 2, i.to_string());
        let mut items: Vec<Item> = (0..30).map(line).collect();
        items.push(Item::Separator);
        items.push(Item::Submenu {
            label: "Mode & More".into(),
            enabled: true,
            items: vec![
                Item::tagged("Add", true, "add"),
                Item::tagged("Screen", true, "screen").checked(true),
            ],
        });
        items
    }

    #[test]
    fn a_menu_is_larger_than_the_window_of_its_panel() {
        let mut d = Desktop::new(items());
        assert_eq!(d.outcome, Some(Outcome::Waiting));
        let [menu] = d.windows()[..] else {
            panic!("{:?}", d.windows());
        };
        assert_eq!(menu.min, PANEL.min + vec2(20.0, 30.0));
        assert!(menu.height() > 4.0 * PANEL.height(), "{menu:?}");
        // The greyed line does nothing; another one is handed to the popup.
        d.click("Line 2");
        assert_eq!(d.outcome, Some(Outcome::Waiting));
        d.click("Line 7");
        assert_eq!(d.chosen(), Some("7"));
        assert!(d.windows().is_empty() && !d.popup);
    }

    #[test]
    fn a_submenu_has_a_window_beside_its_line() {
        let mut d = Desktop::new(items());
        d.point("Mode & More");
        let [menu, submenu] = d.windows()[..] else {
            panic!("{:?}", d.windows());
        };
        assert!(
            (submenu.left() - menu.right()).abs() < 2.0,
            "{menu:?} {submenu:?}"
        );
        assert!(submenu.top() > menu.center().y && submenu.bottom() <= SCREEN.bottom());
        d.point("Screen");
        assert_eq!(d.windows().len(), 2);
        // Back in the menu another line closes it.
        d.point("Line 20");
        assert_eq!(d.windows().len(), 1);
        d.point("Mode & More");
        d.click("Screen");
        assert_eq!(d.chosen(), Some("screen"));
        let path = match &d.outcome {
            Some(Outcome::Chosen(chosen)) => chosen.path.clone(),
            other => panic!("{other:?}"),
        };
        assert_eq!(path, [31, 1]);
    }

    #[test]
    fn the_keys_go_through_the_menu() {
        use Key::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Enter, Escape};
        let lines = lines(&items(), "", &|_| None);
        let mut place = Place::default();
        let mut after = |keys: &[Key]| {
            for key in keys {
                assert_eq!(place.key(&lines, *key), Step::Stay, "{key:?}");
            }
            (place.lit.clone(), place.open)
        };
        // Not the greyed line, nor the separator; round at the ends.
        assert_eq!(after(&[ArrowDown, ArrowDown, ArrowDown]), (vec![3], 0));
        assert_eq!(after(&[ArrowUp, ArrowUp, ArrowUp]), (vec![31], 0));
        assert_eq!(after(&[ArrowUp]), (vec![29], 0));
        assert_eq!(after(&[Key::M]), (vec![31], 0));
        assert_eq!(after(&[ArrowRight]), (vec![31, 0], 1));
        assert_eq!(after(&[ArrowRight, ArrowDown]), (vec![31, 1], 1));
        assert_eq!(after(&[ArrowLeft]), (vec![31], 0));
        assert_eq!(after(&[ArrowLeft, Enter, Key::S]), (vec![31, 1], 1));
        assert_eq!(after(&[Escape, Key::L, Key::L]), (vec![1], 0));
        assert_eq!(place.key(&lines, Enter), Step::Choose("1".into()));
        assert_eq!(place.key(&lines, Escape), Step::Close);
        assert_eq!(Place::default().key(&[], ArrowDown), Step::Stay);
        assert_eq!(Place::default().key(&[], ArrowUp), Step::Stay);

        let mut d = Desktop::new(items());
        d.keys(&[ArrowUp, ArrowRight, ArrowDown]);
        assert_eq!(d.windows().len(), 2);
        d.keys(&[Enter]);
        assert_eq!(d.chosen(), Some("screen"));
        let mut d = Desktop::new(items());
        d.keys(&[Escape]);
        assert_eq!(d.outcome, Some(Outcome::Dismissed));
        assert!(d.windows().is_empty() && !d.popup);
    }

    /// The panel was docked or closed while its menu was open.
    #[test]
    fn a_menu_goes_with_its_popup_and_the_next_one_opens() {
        let mut d = Desktop::new(items());
        d.popup = false;
        d.frame();
        d.frame();
        assert!(d.windows().is_empty() && d.menu.owner().is_none());
        d.popup = true;
        for _ in 0..3 {
            d.frame();
        }
        assert_eq!(d.windows().len(), 1);
        // A button went down elsewhere.
        d.menu.close(&d.ctx);
        d.frame();
        assert_eq!(d.outcome, Some(Outcome::Dismissed));
        d.popup = true;
        for _ in 0..3 {
            d.frame();
        }
        assert_eq!(d.windows().len(), 1);
    }

    #[test]
    fn a_menu_that_fits_is_drawn_in_the_panel() {
        let mut d = Desktop::new(vec![Item::tagged("One", true, "1")]);
        d.frame();
        assert_eq!(d.outcome, Some(Outcome::Draw));
        assert!(d.windows().is_empty());
        // One that hangs over the edge of the screen: it could be drawn where nobody sees it.
        (d.panel, d.popup) = (PANEL.translate(vec2(1000.0, 0.0)), true);
        for _ in 0..3 {
            d.frame();
        }
        let [menu] = d.windows()[..] else {
            panic!("{:?}", d.windows());
        };
        assert!(SCREEN.contains_rect(menu), "{menu:?}");
        d.click("One");
        assert_eq!(d.chosen(), Some("1"));
    }

    #[test]
    fn menus_stay_on_the_screen() {
        let size = vec2(300.0, 400.0);
        let at = |x, y| Rect::from_min_size(pos2(x, y), Vec2::ZERO);
        let min = |beside, submenu| placed(beside, submenu, size, SCREEN).min;
        assert_eq!(min(at(100.0, 100.0), false), pos2(100.0, 100.0));
        // At the pointer's other side.
        assert_eq!(min(at(1500.0, 900.0), false), pos2(1200.0, 500.0));
        // A list hangs from its button, or stands on it, with the edge that has the room.
        let button = |x, y| Rect::from_min_size(pos2(x, y), vec2(120.0, 20.0));
        assert_eq!(min(button(100.0, 100.0), false), pos2(100.0, 120.0));
        assert_eq!(min(button(1450.0, 700.0), false), pos2(1270.0, 300.0));
        // Neither below nor above it is room: beside it, not over it.
        let long = |beside| placed(beside, false, vec2(300.0, 900.0), SCREEN);
        assert_eq!(long(button(100.0, 500.0)).min, pos2(220.0, 100.0));
        assert_eq!(long(button(1300.0, 500.0)).min, pos2(1000.0, 100.0));
        let high = placed(at(100.0, 300.0), false, vec2(300.0, 900.0), SCREEN);
        assert_eq!(high.min, pos2(100.0, 100.0));
        let higher = placed(at(100.0, 300.0), false, vec2(300.0, 5000.0), SCREEN);
        assert_eq!(higher.y_range(), SCREEN.y_range());
        // A submenu: right of the line, or left of it, moved up at the bottom.
        let line = |x| Rect::from_min_size(pos2(x, 800.0), vec2(200.0, 20.0));
        assert_eq!(min(line(100.0), true), pos2(300.0, 600.0));
        assert_eq!(min(line(1350.0), true), pos2(1050.0, 600.0));
        // Nobody said where the screens are.
        let anywhere = placed(at(5000.0, 5000.0), false, size, Rect::EVERYTHING);
        assert_eq!(anywhere, Rect::from_min_size(pos2(5000.0, 5000.0), size));
    }
}
