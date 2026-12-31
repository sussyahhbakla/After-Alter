//! The same editable family field in Character and Properties.
use super::search::{Hit, fold};
use super::{Catalog, Family, catalog};
use crate::ae_panels::character::{self, Gesture};
use crate::ae_panels::text_menu::Selection;
use crate::dialogs::project_fonts;
use bae_ui::icons::{self, Icon};
use bae_ui::theme::{self, color};
use bae_ui::{Accessible as _, PanelContext, tr};
use egui::{Id, Key, Modifiers, Popup, Rect, Sense, Ui, WidgetType, pos2, vec2};
use serde_json::json;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
enum Row {
    Heading(&'static str),
    Family(usize, Hit),
}

#[derive(Clone, Default)]
struct Picker {
    text: String,
    query: String,
    favorites: BTreeSet<String>,
    starred: bool,
    variable: bool,
    indexed: Option<(usize, bool)>,
    rows: Vec<Row>,
    cursor: usize,
    navigating: bool,
    hovered: Option<(usize, f64)>,
    preview: Option<String>,
    composing: bool,
    opening: bool,
}

impl Picker {
    fn rebuild(&mut self, catalog: &Catalog, recent: &[String]) {
        self.indexed = Some((catalog.generation, catalog.indexed()));
        self.rows.clear();
        let allows = |f: &Family| {
            (!self.starred || self.favorites.contains(&f.name))
                && (!self.variable || f.faces().iter().any(|face| face.instance.is_some()))
        };
        if self.query.is_empty() {
            if !self.starred {
                let mut section = |heading, names: &[String]| {
                    let mut first = true;
                    for name in names {
                        if let Some((i, _)) = catalog.lookup(name)
                            && allows(&catalog.families[i])
                        {
                            if first {
                                self.rows.push(Row::Heading(heading));
                                first = false;
                            }
                            self.rows.push(Row::Family(i, Hit::default()));
                        }
                    }
                };
                section("Recent Fonts", recent);
                section(
                    "Favorite Fonts",
                    &self.favorites.iter().cloned().collect::<Vec<_>>(),
                );
                if !self.rows.is_empty() {
                    self.rows.push(Row::Heading(""));
                }
            }
            for (i, f) in catalog.families.iter().enumerate() {
                if allows(f) {
                    self.rows.push(Row::Family(i, Hit::default()));
                }
            }
        } else {
            let mut ranked = [Vec::new(), Vec::new(), Vec::new()];
            for (i, f) in catalog.families.iter().enumerate() {
                if allows(f)
                    && let Some((rank, hit)) = f.find(&self.query)
                {
                    ranked[rank].push(Row::Family(i, hit));
                }
            }
            for mut group in ranked {
                self.rows.append(&mut group);
            }
        }
        self.cursor = self
            .rows
            .iter()
            .position(|row| matches!(row, Row::Family(..)))
            .unwrap_or(0);
        self.navigating = false;
        self.hovered = None;
    }

    fn step(&mut self, direction: isize) {
        let mut i = self.cursor;
        while let Some(next) = i.checked_add_signed(direction)
            && next < self.rows.len()
        {
            i = next;
            if matches!(self.rows[i], Row::Family(..)) {
                self.cursor = i;
                self.navigating = true;
                break;
            }
        }
    }

    fn edit(&mut self, ui: &mut Ui, id: Id, width: f32) -> (egui::Response, bool, bool, isize) {
        let edit = id.with("edit");
        let label = tr("Set the font family");
        let (rect, anchor) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
        let mut input = rect;
        input.max.x -= 20.0;
        let arrow = Rect::from_min_max(input.right_top(), rect.right_bottom());
        let toggle = ui.interact(arrow, id.with("arrow"), Sense::click());
        let ink = bae_ui::widgets::field_frame(ui.painter(), rect, true, ui.is_enabled());
        icons::paint(
            ui.painter(),
            Rect::from_center_size(arrow.center(), vec2(14.0, 14.0)),
            Icon::ChevronDown,
            ink,
        );
        let focused = ui.memory(|m| m.has_focus(edit));
        let (mut close, enter, step) = ui.input_mut(|input| {
            let mut ime = self.composing;
            for event in &input.events {
                if let egui::Event::Ime(event) = event {
                    match event {
                        egui::ImeEvent::Preedit { text, .. } => self.composing = !text.is_empty(),
                        egui::ImeEvent::Commit(_) => self.composing = false,
                        _ => {}
                    }
                    ime |= self.composing || matches!(event, egui::ImeEvent::Commit(_));
                }
            }
            if ime || !focused {
                return (false, false, 0);
            }
            let mut pressed = |key| input.consume_key(Modifiers::NONE, key);
            (
                pressed(Key::Escape),
                pressed(Key::Enter),
                pressed(Key::ArrowDown) as isize - pressed(Key::ArrowUp) as isize,
            )
        });
        let field = ui.place(
            input,
            egui::TextEdit::singleline(&mut self.text)
                .id(edit)
                .font(theme::body())
                .frame(egui::Frame::NONE)
                .desired_width(input.width())
                .return_key(None),
        );
        let field = field.labeled_value(WidgetType::TextEdit, label, &self.text);
        bae_ui::a11y::value_source(&field, bae_ui::a11y::VERBATIM_VALUE);
        if field.changed() {
            self.query = fold(&self.text);
            self.indexed = None;
        }
        close |= toggle.clicked() || !ui.is_enabled();
        (anchor, close, enter, step)
    }

    /// The clicked row and the one to preview, if any.
    fn menu(
        &mut self,
        ui: &mut Ui,
        resources: &bae_app::Resources,
        catalog: &Catalog,
        active: Option<&Family>,
        step: isize,
    ) -> (Option<usize>, Option<usize>) {
        let prefs = crate::prefs::current(resources);
        let english = prefs.bool(bae_prefs::keys::SHOW_ENGLISH_FONT_NAMES);
        let mut pick = None;
        let mut preview = None;
        let height = match prefs.str("type.font_preview_size") {
            "medium" => 26.0,
            "large" => 34.0,
            "extra_large" => 42.0,
            _ => 20.0,
        };
        ui.set_width(300.0);
        ui.horizontal(|ui| {
            let star = character::style_button(
                ui,
                self.starred,
                None,
                "",
                tr("Show Favorite Fonts Only"),
                true,
            );
            paint_star(ui, &star, self.starred);
            if star.clicked() {
                self.starred = !self.starred;
                self.indexed = None;
            }
            if character::style_button(
                ui,
                self.variable,
                None,
                "T↔",
                tr("Show Variable Fonts Only"),
                true,
            )
            .clicked()
            {
                self.variable = !self.variable;
                self.indexed = None;
            }
        });
        let reset = self.indexed != Some((catalog.generation, catalog.indexed()));
        if reset {
            let count = prefs.str("type.recent_fonts_count").parse().unwrap_or(0);
            let recent = project_fonts::recent(resources, count);
            self.rebuild(catalog, &recent);
        }
        if step != 0 {
            self.step(step);
        } else if ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO) {
            self.navigating = false;
        }
        if self.rows.is_empty() {
            if catalog.indexed() || !self.query.is_empty() {
                ui.label(tr("No matching fonts"));
            } else {
                ui.spinner();
            }
            return (None, None);
        }
        let room = bae_ui::native_menu::room(ui.ctx()).y - ui.spacing().menu_margin.sum().y - 30.0;
        let max_height = room.clamp(60.0, 320.0);
        let mut area = egui::ScrollArea::vertical().max_height(max_height);
        if reset {
            area = area.vertical_scroll_offset(0.0);
        } else if step != 0 {
            let y = self.cursor as f32 * (height + ui.spacing().item_spacing.y);
            area = area.vertical_scroll_offset((y - max_height * 0.5).max(0.0));
        }
        let mut hovered = None;
        area.show_rows(ui, height, self.rows.len(), |ui, rows| {
            for i in rows {
                let (index, hit) = match self.rows[i] {
                    Row::Heading("") => {
                        ui.add_sized([280.0, height], egui::Separator::default().horizontal());
                        continue;
                    }
                    Row::Heading(title) => {
                        ui.add_sized([280.0, height], egui::Label::new(tr(title)));
                        continue;
                    }
                    Row::Family(index, hit) => (index, hit),
                };
                let f = &catalog.families[index];
                let name = f.shown(english);
                let selected = if self.navigating || !self.query.is_empty() {
                    self.cursor == i
                } else {
                    active.is_some_and(|a| a.name == f.name)
                };
                let (row_id, mut row) = ui.allocate_space(vec2(ui.available_width(), height));
                let mut star = row;
                star.max.x = row.left() + 22.0;
                row.min.x = star.right();
                if favorite_button(ui, star, name, self.favorites.contains(&f.name)) {
                    project_fonts::toggle_favorite(resources, &f.name);
                    self.favorites = project_fonts::favorites(resources);
                    self.indexed = None;
                    ui.ctx().request_repaint();
                }
                let response = ui.interact(row, row_id, Sense::click()).labeled_toggle(
                    WidgetType::SelectableLabel,
                    name,
                    selected,
                );
                bae_ui::a11y::value_source(&response, bae_ui::a11y::VERBATIM_VALUE);
                if selected || response.hovered() {
                    let visuals = ui.style().interact_selectable(&response, selected);
                    ui.painter().rect_filled(row, 3.0, visuals.bg_fill);
                }
                let colors = if selected {
                    [color::ON_ACCENT; 3]
                } else {
                    [
                        ui.visuals().text_color(),
                        color::ACCENT_HOVER,
                        color::ICON_DIM,
                    ]
                };
                let mut text = row.shrink2(vec2(4.0, 0.0));
                text.max.x -= height * super::ASPECT;
                draw_name(ui, text, name, f, hit, self.query.len(), colors);
                super::sample(ui, row, index, height, colors[0]);
                if response.clicked() {
                    pick = Some(i);
                }
                if response.hovered() {
                    hovered = Some(i);
                }
            }
        });

        if self.navigating {
            preview = Some(self.cursor);
        } else if let Some(i) = hovered {
            // Moving across rows must not reshape or rasterize every family.
            let now = ui.input(|i| i.time);
            let (_, since) = self
                .hovered
                .filter(|(row, _)| *row == i)
                .unwrap_or((i, now));
            self.hovered = Some((i, since));
            let wait = 0.075 - (now - since);
            if wait <= 0.0 {
                preview = Some(i);
            } else {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(wait));
            }
        } else {
            self.hovered = None;
        }
        (pick, preview)
    }

    fn preview(&mut self, ui: &Ui, cx: &mut PanelContext<'_>, face: Option<&str>) {
        if self.preview.as_deref() == face {
            return;
        }
        let selection = Selection::read(cx);
        if let Some(font) = face {
            if selection.layers.is_empty() {
                return;
            }
            selection.send(cx, json!({"font": font}), Gesture::Live);
        } else {
            selection.send(cx, json!({}), Gesture::Ended);
        }
        self.preview = face.map(str::to_owned);
        ui.ctx().request_repaint();
    }
}

pub(crate) fn family_field(ui: &mut Ui, id: Id, cx: &mut PanelContext<'_>, font: &str, width: f32) {
    field(ui, id, cx, font, width, catalog().as_deref());
}

fn field(
    ui: &mut Ui,
    id: Id,
    cx: &mut PanelContext<'_>,
    font: &str,
    width: f32,
    catalog: Option<&Catalog>,
) {
    let active = catalog.and_then(|c| c.lookup(font).map(|(i, _)| &c.families[i]));
    let prefs = crate::prefs::current(cx.resources);
    let english = prefs.bool(bae_prefs::keys::SHOW_ENGLISH_FONT_NAMES);
    let missing = character::missing_label(catalog.is_some(), active.is_none(), font);
    let shown = missing
        .as_deref()
        .unwrap_or_else(|| active.map_or(font, |f| f.shown(english)));
    let label = tr("Set the font family");
    let edit = id.with("edit");
    let mut state = ui.data_mut(|d| d.remove_temp::<Picker>(id));
    if !Popup::is_id_open(ui.ctx(), id) {
        if let Some(previous) = &mut state {
            previous.preview(ui, cx, None);
            ui.memory_mut(|m| m.surrender_focus(edit));
        }
        let response = character::combo_sized(ui, shown, egui::vec2(width, 22.0), label);
        bae_ui::a11y::value_source(&response, bae_ui::a11y::VERBATIM_VALUE);
        let response = response.on_hover_ui(|ui| {
            ui.set_max_width(ui.spacing().tooltip_width);
            ui.label(label);
            #[cfg(target_os = "linux")]
            if missing.is_some() {
                ui.label(project_fonts::with_stand_in(font).0);
            }
        });
        if response.clicked() {
            let picker = Picker {
                text: shown.to_owned(),
                opening: true,
                favorites: project_fonts::favorites(cx.resources),
                ..Picker::default()
            };
            ui.data_mut(|d| d.insert_temp(id, picker));
            Popup::open_id(ui.ctx(), id);
            let mut text = egui::text_edit::TextEditState::default();
            use egui::text::{CCursor, CCursorRange};
            text.cursor.set_char_range(Some(CCursorRange::two(
                CCursor::new(0),
                CCursor::new(shown.chars().count()),
            )));
            text.store(ui.ctx(), edit);
            ui.ctx().request_repaint();
        }
        return;
    }
    let mut state = state.unwrap_or_default();
    // AccessKit needs the focused node in this frame's tree. The click
    // frame still contains the closed combo, not the editor.
    if std::mem::take(&mut state.opening) {
        ui.memory_mut(|m| m.request_focus(edit));
    }
    let (anchor, mut close, enter, step) = state.edit(ui, id, width);
    let mut pick = None;
    let mut preview = None;
    let popup = Popup::menu(&anchor)
        .id(id)
        .open_memory(None)
        .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
        .show(|ui| {
            let Some(catalog) = catalog else {
                ui.spinner();
                return;
            };
            (pick, preview) = state.menu(ui, cx.resources, catalog, active, step);
            if enter && !state.rows.is_empty() {
                pick = Some(state.cursor);
            }
        });
    if let Some(popup) = popup {
        close |= popup.response.clicked_elsewhere() && anchor.clicked_elsewhere();
    }
    close |= !Popup::is_id_open(ui.ctx(), id);
    let choice = |i| {
        let Row::Family(index, hit) = *state.rows.get(i)? else {
            return None;
        };
        let family = &catalog?.families[index];
        Some((family, hit.face(family)))
    };
    if !close && let Some((family, face)) = pick.and_then(choice) {
        project_fonts::selected(cx.resources, &family.name);
        Selection::read(cx).apply(cx, json!({"font": face}));
        state.preview = None;
        close = true;
    }
    if close {
        state.preview(ui, cx, None);
        ui.memory_mut(|m| m.surrender_focus(edit));
        Popup::close_id(ui.ctx(), id);
    } else {
        let face = preview.and_then(choice).map(|(_, face)| face);
        state.preview(ui, cx, face);
        // A star or filter click gives the field its focus back. Repeated
        // requests while typing would interrupt an active IME preedit.
        ui.memory_mut(|m| {
            if !m.has_focus(edit) {
                m.request_focus(edit);
            }
        });
        ui.data_mut(|d| d.insert_temp(id, state));
    }
}

fn favorite_button(ui: &Ui, rect: Rect, name: &str, on: bool) -> bool {
    let tip = tr(if on {
        "Remove from Favorites"
    } else {
        "Add to Favorites"
    });
    let response = ui
        .interact(rect, ui.next_auto_id().with("star"), Sense::click())
        .labeled_toggle(WidgetType::Button, &format!("{tip}: {name}"), on)
        .on_hover_text(tip);
    paint_star(ui, &response, on);
    response.clicked()
}

fn paint_star(ui: &Ui, response: &egui::Response, on: bool) {
    let ink = if on {
        color::ACCENT_HOVER
    } else if response.hovered() {
        color::TEXT_STRONG
    } else {
        color::ICON_DIM
    };
    let rect = Rect::from_center_size(response.rect.center(), vec2(16.0, 16.0));
    if on {
        icons::paint(ui.painter(), rect, Icon::Star, ink);
    } else {
        icons::outline(ui.painter(), rect, Icon::Star, egui::Stroke::new(1.0, ink));
    }
}

fn draw_name(
    ui: &Ui,
    rect: Rect,
    name: &str,
    family: &Family,
    hit: Hit,
    len: usize,
    [ink, matched, alias]: [egui::Color32; 3],
) {
    let pos = pos2(rect.left(), rect.center().y);
    if len == 0 {
        bae_ui::widgets::clipped_text(ui.painter(), pos, name, theme::body(), ink, rect.width());
        return;
    }
    let (text, range) = hit.highlight(family, len);
    let mut job = egui::text::LayoutJob::default();
    let mut append = |text, color| {
        job.append(
            text,
            0.0,
            egui::TextFormat {
                font_id: theme::body(),
                color,
                ..Default::default()
            },
        )
    };
    append(&text[..range.start], ink);
    append(&text[range.clone()], matched);
    append(&text[range.end..], ink);
    if name != text {
        append("  ", ink);
        append(name, alias);
    }
    let galley = ui.painter().layout_job(job);
    let offset = galley
        .rows
        .first()
        .and_then(|row| {
            row.glyphs
                .get(text[..range.end].chars().count().saturating_sub(1))
        })
        .map_or(0.0, |g| (g.pos.x + g.advance_width - rect.width()).max(0.0));
    ui.painter().with_clip_rect(rect).galley(
        pos - vec2(offset, galley.size().y * 0.5),
        galley,
        ink,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use bae_text::{FontFace, FontInstance};

    fn fixture(count: usize) -> Catalog {
        let names = (0..count).map(|i| format!("Source Han Sans-{i}")).collect();
        let catalog = Catalog::new(names, std::sync::mpsc::channel().0, 0, 0);
        for (i, family) in catalog.families.iter().enumerate() {
            let _ = family.chinese.set(Some(format!("思源黑体 {i}")));
            let _ = family.faces.set(vec![FontFace {
                family: family.name.clone(),
                postscript_name: format!("SourceHanSans{i}-Bold"),
                weight: 700.0,
                italic: false,
                width: 1.0,
                instance: (i == 1).then(|| FontInstance {
                    font: "SourceHanSans".into(),
                    style: "Bold".into(),
                    variation: vec![(*b"wght", 700.0)],
                    prefix: String::new(),
                }),
            }]);
            family.index_aliases();
        }
        let _ = catalog.by_face.set(Default::default());
        catalog
    }

    #[test]
    fn font_picker_names_sounds_and_postscript_highlight_the_original_characters() {
        let fonts = fixture(1);
        let f = &fonts.families[0];
        for (typed, expected) in [
            ("hAn-sanS0", "Han Sans-0"),
            ("源黑", "源黑"),
            ("yUAn hEi", "源黑"),
            ("Y-H-T", "源黑体"),
            ("uAn", "源"),
            ("0BoLD", "0-Bold"),
        ] {
            let query = fold(typed);
            let (_, hit) = f
                .find(&query)
                .unwrap_or_else(|| panic!("no match for {typed}"));
            let (name, range) = hit.highlight(f, query.len());
            assert_eq!(&name[range], expected, "{typed}");
            if typed == "0BoLD" {
                assert_eq!(hit.face(f), "SourceHanSans0-Bold");
            }
        }
        assert!(f.find("uninstalled").is_none());
    }

    #[test]
    fn font_picker_filters_combine_and_the_cursor_skips_headers() {
        let fonts = fixture(3);
        let mut picker = Picker::default();
        picker.favorites.insert("Missing".into());
        picker.favorites.insert(fonts.families[1].name.clone());
        picker.rebuild(&fonts, &[fonts.families[2].name.clone()]);
        assert!(matches!(
            picker.rows[..],
            [
                Row::Heading("Recent Fonts"),
                Row::Family(2, _),
                Row::Heading("Favorite Fonts"),
                Row::Family(1, _),
                Row::Heading(""),
                Row::Family(0, _),
                Row::Family(1, _),
                Row::Family(2, _),
            ]
        ));
        picker.step(1);
        assert_eq!(picker.cursor, 3);
        picker.step(-1);
        assert_eq!(picker.cursor, 1);
        picker.starred = true;
        picker.variable = true;
        picker.rebuild(&fonts, &[]);
        assert!(matches!(picker.rows[..], [Row::Family(1, _)]));
        picker.query = "sans2".into();
        picker.rebuild(&fonts, &[]);
        assert!(picker.rows.is_empty());
    }

    #[test]
    fn font_picker_one_keystroke_across_1500_families() {
        let fonts = fixture(1500);
        let ctx = bae_ui::testing::ctx_with_fonts();
        ctx.enable_accesskit();
        bae_ui::a11y::install(&ctx);
        let id = Id::new("picker");
        let panel = bae_ui::PanelId::new("character");
        let author = bae_model::AuthorId::new("user:test").unwrap();
        let stage = bae_model::Stage::new();
        let mut resources = bae_app::Resources::new();
        resources.insert(crate::SharedSession::default());
        resources.insert(crate::SharedDialogs::default());
        let frame = |events| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(900.0, 600.0))),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let mut requests = bae_ui::PanelRequests::default();
                let mut cx = PanelContext::new(
                    &panel,
                    "character",
                    &stage,
                    &author,
                    &resources,
                    &mut requests,
                );
                field(ui, id, &mut cx, "", 122.0, Some(&fonts));
            });
            output.textures_delta.clear();
            let update = output.platform_output.accesskit_update.unwrap();
            assert!(update.nodes.iter().any(|(node, _)| *node == update.focus));
        };
        let pos = pos2(45.0, 15.0);
        frame(vec![]);
        frame(vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        frame(vec![]);
        frame(vec![]);
        assert!(ctx.text_edit_focused());
        let start = std::time::Instant::now();
        frame(vec![egui::Event::Text("黑".into())]);
        let elapsed = start.elapsed();
        let picker = ctx.data_mut(|d| d.remove_temp::<Picker>(id)).unwrap();
        assert_eq!(picker.query, "黑");
        assert_eq!(picker.rows.len(), 1500);
        eprintln!("1500 indexed families, one key to filtered list: {elapsed:?}");
        assert!(elapsed < std::time::Duration::from_millis(50));
    }
}
