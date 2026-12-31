//! Preferences ▸ About, which Help ▸ About BAE… opens as well: what BAE is, its version, who
//! makes it, and where both are on the web ([`bae_platform::links`] has the project's
//! addresses, [`PAGES`] the maker's).

use bae_platform::links;
use bae_ui::a11y::Accessible as _;
use bae_ui::icons::{self, Icon};
use bae_ui::settings::HostPage;
use bae_ui::theme::{self, color};
use bae_ui::{dialog, widgets};
use egui::{Color32, Pos2, Rect, Sense, Stroke, TextureHandle, Ui, pos2, vec2};

use crate::i18n::tr;

/// Who makes BAE, by the names they go by in public, in the Chinese program and in others:
/// these two and no other. Then what their site calls itself.
const MAKER: [&str; 2] = ["爱学习的LLLL", "FELIXDAD"];
const STUDIO: &str = "RimLight Studio";
/// A picture of theirs, shown round: a square PNG of twice [`FACE_SIZE`], at most 40 KB. None:
/// a ball with a light behind its edge ([`rim_light`]).
const FACE: Option<&[u8]> = None;
const FACE_SIZE: f32 = 40.0;
/// What they say to everybody, in their words ([`ZH`] has them as they wrote them).
/// From the next version after New Year's Day on without the New Year in it, in both.
const WISH: &str = "Stay passionate, stay curious, stay humble. I wish everyone good health, and a happy New Year.";

/// A link with a card of its own: what it is called and what is written below (both for [`tr`];
/// nothing: the address), where it leads, its sign.
type Link = (&'static str, &'static str, &'static str, Sign);

enum Sign {
    Icon(Icon),
    Letter(&'static str),
}
use Sign::{Icon as Drawn, Letter};

/// The maker's own pages. One more place is one more line here.
#[rustfmt::skip]
const PAGES: &[Link] = &[
    ("GitHub", MAKER[1], "https://github.com/FELIXDAD", Letter("G")),
    ("Bilibili", "UID 18607843", "https://space.bilibili.com/18607843", Letter("B")),
    ("Website", "", links::SITE, Drawn(Icon::Home)),
];
#[rustfmt::skip]
const PROJECT: &[Link] = &[
    ("Repository", "", links::REPOSITORY, Drawn(Icon::Flowchart)),
    ("Video Introduction (in Chinese)", "", links::VIDEO, Drawn(Icon::PlayCircle)),
];

/// The page's id in Preferences.
pub const PAGE: &str = "about";
/// What the shell runs: they need to know the graphics card and BAE's folders.
pub const REPORT: &str = "about.report";
pub const LOGS: &str = "about.logs";

/// The picture of the QQ group, a code to scan: as QQ makes it, in fewer colours. It says
/// [`links::JOIN_QQ_GROUP`].
const GROUP: &[u8] = include_bytes!("../../../../assets/about/qq-group-1.png");
/// Its name where the program does not speak Chinese.
const GROUP_NAME: &str = "BAE Users Group 1 (in Chinese)";
/// How large it is shown, in points: its own pixels where a point has two.
const GROUP_SIZE: f32 = 180.0;
const ICON_SIZE: f32 = 84.0;
/// A card is at least this wide, and this high.
const CARD: egui::Vec2 = vec2(168.0, 52.0);
/// Between the cards.
const GAP: f32 = 8.0;
const HOW_TO_REPORT: &str = if links::TAKES_REPORTS {
    "Opens GitHub with BAE's version, the system and the graphics card filled in. Nothing is sent before you submit it there."
} else {
    "Shows BAE's version, the system, the graphics card and what went wrong lately, for you to copy. Nothing is sent."
};
/// The systems this BAE is published for.
const SYSTEMS: &str = match cfg!(target_os = "linux") {
    true => "Linux",
    false => "macOS · Windows",
};
/// (No plug-ins of After Effects run on Linux yet: `plugin_failures.rs` says so there.)
const KEEP: &str = match cfg!(target_os = "linux") {
    true => "Open your .aep directly and keep your AE scripts.",
    false => "Open your .aep directly and keep your AE plug-ins and scripts.",
};
/// What BAE is short for.
const FULL_NAME: &str = "BetterEffects";
const INDEPENDENT: &str = "Works with After Effects projects. BAE is an independent program and is not affiliated with Adobe. After Effects is a trademark of Adobe.";
/// How long "Copied" stays, in seconds.
const COPIED: f64 = 1.5;

pub const ZH: &[(&str, &str)] = &[
    (
        INDEPENDENT,
        "兼容 After Effects 工程。BAE 是独立的软件，与 Adobe 没有关系；After Effects 是 Adobe 的商标。",
    ),
    // (The command's name too: the shell's menu says it before that table is in.)
    ("Report a Problem...", "报告问题..."),
    ("Click to copy", "点一下复制"),
    ("Copied", "已复制"),
    ("What's New", "更新了什么"),
    (
        "A free, open-source After Effects alternative.",
        "开源、免费的 AE 替代品。",
    ),
    (
        KEEP,
        if cfg!(target_os = "linux") {
            "直接打开你的 .aep，AE 的脚本接着用。"
        } else {
            "直接打开你的 .aep，AE 的插件和脚本接着用。"
        },
    ),
    ("Version", "版本"),
    ("License", "许可证"),
    ("Runs on", "系统"),
    (
        WISH,
        "保持热爱，保持好学，保持谦虚，最后祝大家有个好的身体，元旦快乐",
    ),
    ("Website", "个人网站"),
    ("Bilibili", "B 站主页"),
    ("UID 18607843", MAKER[0]),
    ("Repository", "GitHub 仓库"),
    ("Open Log Folder", "打开日志文件夹"),
    (
        HOW_TO_REPORT,
        if links::TAKES_REPORTS {
            "会打开 GitHub，填好 BAE 版本、系统和显卡，其余的你来写。在那边点提交之前，什么都不会发出去。"
        } else {
            "会显示 BAE 版本、系统、显卡和最近出的问题，供你复制。什么都不会发出去。"
        },
    ),
    ("Video Introduction (in Chinese)", "视频介绍"),
    ("QQ Group", "QQ 群"),
    (GROUP_NAME, links::QQ_GROUP_NAME),
    (
        "Scan the code with QQ, or click it.",
        "用 QQ 扫这个码，或者点它。",
    ),
    ("Group number: {number}", "群号：{number}"),
    ("Copy Number", "复制群号"),
    ("Join the QQ Group", "加入 QQ 群"),
];

pub fn page() -> HostPage {
    let mut about = About::default();
    Box::new(move |ui| about.ui(ui))
}

#[derive(Default)]
struct About {
    group: Option<TextureHandle>,
    face: Option<TextureHandle>,
    loaded: bae_ui::LoadedInto,
    /// What was copied last, and when.
    copied: Option<(&'static str, f64)>,
}

fn open(address: &str) {
    bae_platform::open(std::path::Path::new(address));
}

/// An address without what every one has.
fn short(address: &str) -> &str {
    let address = address.strip_prefix("https://").unwrap_or(address);
    let address = address.strip_prefix("www.").unwrap_or(address);
    address.trim_end_matches('/')
}

fn bold(ui: &Ui, size: f32) -> egui::FontId {
    theme::bold(ui.ctx(), size).unwrap_or_else(|| egui::FontId::proportional(size))
}

fn dim(text: &str) -> egui::RichText {
    egui::RichText::new(text).color(color::TEXT_DIM)
}

fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(12.0);
    let font = bold(ui, 13.0);
    let text = egui::RichText::new(text).font(font);
    ui.label(text.color(color::TEXT_STRONG));
}

/// The ground of a card.
fn plate(hovered: bool) -> (Color32, Stroke) {
    let line = if hovered {
        color::ACCENT
    } else {
        color::DIVIDER
    };
    let fill = if hovered {
        color::ROW
    } else {
        color::TIMELINE_BG
    };
    (fill, Stroke::new(1.0, line))
}

/// What GitHub's front page has under a project's name: a word and, on blue, what it is.
/// `label`: all of it for who does not see it.
fn badge(ui: &mut Ui, word: &str, what: &str, label: &str, sense: Sense) -> egui::Response {
    const SIDE: f32 = 7.0;
    let text = |text: &str, ink| {
        let text = text.to_owned();
        ui.painter().layout_no_wrap(text, theme::small(), ink)
    };
    let (left, right) = (text(word, color::TEXT), text(what, color::ON_ACCENT));
    let split = left.size().x + 2.0 * SIDE;
    let size = vec2(split + right.size().x + 2.0 * SIDE, 20.0);
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let resp = resp.labeled(egui::WidgetType::Link, label);
    let (first, second) = rect.split_left_right_at_x(rect.left() + split);
    let round = |west, east| egui::CornerRadius {
        nw: west,
        sw: west,
        ne: east,
        se: east,
    };
    let p = ui.painter();
    p.rect_filled(first, round(4, 0), color::BUTTON_ON);
    let lit = sense.senses_click() && resp.hovered();
    let blue = if lit {
        color::ACCENT
    } else {
        color::ACCENT_DARK
    };
    p.rect_filled(second, round(0, 4), blue);
    for (part, galley) in [(first, left), (second, right)] {
        let ink = Color32::PLACEHOLDER;
        p.galley(part.center() - galley.size() / 2.0, galley, ink);
    }
    if sense.senses_click() {
        return resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    }
    resp
}

/// The picture `file` in a circle, kept in `texture`.
fn face(ui: &mut Ui, texture: &mut Option<TextureHandle>, file: &[u8]) {
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(FACE_SIZE), Sense::hover());
    if texture.is_none() {
        let load = |image| {
            let how = egui::TextureOptions::LINEAR;
            ui.ctx().load_texture("bae.about.face", image, how)
        };
        *texture = decoded(file).map(load);
    }
    if let Some(texture) = texture {
        let all = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        let round = egui::epaint::RectShape::filled(rect, FACE_SIZE / 2.0, Color32::WHITE);
        ui.painter().add(round.with_texture(texture.id(), all));
    }
}

/// A ball in the dark with a light behind its edge.
fn rim_light(ui: &mut Ui, side: f32) {
    const STEPS: i32 = 40;
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(side), Sense::hover());
    let (middle, r) = (rect.center(), side / 2.0 - 1.5);
    let p = ui.painter();
    p.circle_filled(middle, side / 2.0, color::FIELD);
    let at = |i: i32| {
        // From the left over the top to the right, brightest at the upper right.
        let turn = i as f32 / STEPS as f32;
        let angle = std::f32::consts::PI * (1.05 + 1.1 * turn);
        middle + vec2(angle.cos(), angle.sin()) * r
    };
    for i in 0..STEPS {
        let far = (i as f32 / STEPS as f32 - 0.62).abs() / 0.62;
        let light = (1.0 - far).max(0.0).powi(2);
        let ink = theme::lerp(color::FIELD, color::ACCENT_HOVER, light);
        p.line_segment([at(i), at(i + 1)], Stroke::new(1.0 + 2.0 * light, ink));
    }
}

/// The cards of `links`, up to three side by side where there is room.
fn cards(ui: &mut Ui, links: &[Link]) {
    let room = ui.available_width();
    let fit = (((room + GAP) / (CARD.x + GAP)) as usize).clamp(1, 3);
    // (Full rows where that is possible.)
    let full = (2..=fit).rev().find(|n| links.len().is_multiple_of(*n));
    let columns = full.unwrap_or(fit);
    let width = ((room - GAP * (columns as f32 - 1.0)) / columns as f32).floor();
    ui.spacing_mut().item_spacing = egui::Vec2::splat(GAP);
    for row in links.chunks(columns) {
        ui.horizontal(|ui| {
            for link in row {
                card(ui, width, link);
            }
        });
    }
}

/// One link: its sign, its name with a line below, and an arrow that says it leads out.
fn card(ui: &mut Ui, width: f32, (name, below, address, sign): &Link) {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, CARD.y), Sense::click());
    let resp = resp.labeled(egui::WidgetType::Link, tr(name));
    let hovered = resp.hovered();
    let (large, letter) = (bold(ui, 12.5), bold(ui, 16.0));
    let p = ui.painter();
    let (fill, line) = plate(hovered);
    p.rect(rect, 6.0, fill, line, egui::StrokeKind::Inside);
    let middle = rect.center().y;
    let mark = Rect::from_center_size(pos2(rect.left() + 26.0, middle), egui::Vec2::splat(32.0));
    p.rect_filled(mark, 6.0, color::BUTTON_ON);
    match sign {
        Drawn(icon) => icons::paint(p, mark.shrink(7.0), *icon, color::TEXT_STRONG),
        Letter(text) => {
            let center = egui::Align2::CENTER_CENTER;
            p.text(mark.center(), center, *text, letter, color::TEXT_STRONG);
        }
    }
    // An arrow to the upper right.
    let tip = pos2(rect.right() - 13.0, middle - 3.5);
    let ink = if hovered {
        color::ACCENT
    } else {
        color::ICON_DIM
    };
    let stroke = Stroke::new(1.2, ink);
    p.line_segment([tip + vec2(-7.0, 7.0), tip], stroke);
    p.line(
        vec![tip + vec2(-5.5, 0.0), tip, tip + vec2(0.0, 5.5)],
        stroke,
    );

    let left = mark.right() + 10.0;
    let room = tip.x - 16.0 - left;
    let line = |text: &str, font, ink| {
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, ink);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        p.layout_job(job)
    };
    let name = line(tr(name), large, color::TEXT_STRONG);
    let place = match *below {
        "" => short(address),
        below => tr(below),
    };
    let place = line(place, theme::small(), color::TEXT_DIM);
    let top = middle - (name.size().y + 2.0 + place.size().y) / 2.0;
    let second = top + name.size().y + 2.0;
    p.galley(pos2(left, top), name, Color32::PLACEHOLDER);
    p.galley(pos2(left, second), place, Color32::PLACEHOLDER);
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    if resp.on_hover_text(*address).clicked() {
        open(address);
    }
}

impl About {
    /// Draws the page; what was pressed that the shell runs.
    fn ui(&mut self, ui: &mut Ui) -> Option<&'static str> {
        let mut pressed = None;
        if self.loaded.another(ui.ctx()) {
            (self.group, self.face) = (None, None);
        }
        // (The scroll bar comes over the right edge.)
        ui.set_max_width(ui.available_width() - 8.0);
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            icon(ui, ICON_SIZE);
            ui.add_space(10.0);
            ui.vertical(|ui| self.head(ui, &mut pressed));
        });
        ui.add_space(4.0);
        ui.add(egui::Label::new(dim(tr(INDEPENDENT)).font(theme::small())).wrap());

        heading(ui, tr("Author"));
        ui.add_space(2.0);
        self.maker(ui);
        ui.add_space(2.0);
        ui.scope(|ui| cards(ui, PAGES));

        heading(ui, tr("Project"));
        ui.scope(|ui| cards(ui, PROJECT));
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            if dialog::button(ui, tr("Report a Problem..."), 0.0).clicked() {
                pressed = Some(REPORT);
            }
            if dialog::button(ui, tr("Open Log Folder"), 0.0).clicked() {
                pressed = Some(LOGS);
            }
        });
        ui.add(egui::Label::new(dim(tr(HOW_TO_REPORT)).font(theme::small())).wrap());

        heading(ui, tr("QQ Group"));
        let (fill, line) = plate(false);
        let frame = egui::Frame::new()
            .fill(fill)
            .stroke(line)
            .corner_radius(6.0);
        frame.inner_margin(12.0).show(ui, |ui| {
            ui.horizontal(|ui| {
                self.picture(ui);
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    ui.add_space(34.0);
                    self.group(ui);
                });
            });
        });
        ui.add_space(8.0);
        pressed
    }

    /// Its name, what it is, the badges, and what is about this version.
    fn head(&mut self, ui: &mut Ui, pressed: &mut Option<&'static str>) {
        ui.horizontal(|ui| {
            let name = egui::RichText::new(bae_platform::APP_NAME).font(bold(ui, 26.0));
            ui.label(name.color(color::TEXT_STRONG));
            let full = egui::RichText::new(FULL_NAME).size(16.0);
            ui.label(full.color(color::TEXT));
        });
        let what = egui::RichText::new(tr("A free, open-source After Effects alternative."));
        ui.label(what.font(bold(ui, 13.0)).color(color::TEXT_STRONG));
        let more = tr(KEEP);
        ui.add(egui::Label::new(more).wrap());
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let all = super::workspace::about_version();
            let version = badge(
                ui,
                tr("Version"),
                bae_platform::full_version(),
                &all,
                Sense::click(),
            );
            if (version.on_hover_text(format!("{all}\n{}", tr("Click to copy")))).clicked() {
                self.copy(ui, "version", bae_platform::version_line());
            }
            let label = tr("License: {license}").replace("{license}", "Apache-2.0");
            let license = badge(ui, tr("License"), "Apache-2.0", &label, Sense::click());
            if license.on_hover_text(links::LICENSE).clicked() {
                open(links::LICENSE);
            }
            badge(ui, tr("Runs on"), SYSTEMS, SYSTEMS, Sense::hover());
            self.say_copied(ui, "version");
        });
        if !bae_platform::SELF_UPDATE {
            return;
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if dialog::button(ui, tr("Check for Updates..."), 0.0).clicked() {
                *pressed = Some(crate::updates::CHECK_NOW);
            }
            if dialog::button(ui, tr("What's New"), 0.0).clicked() {
                open(&links::github_downloads(Some(bae_platform::VERSION)));
            }
            for place in super::downloads::places(None) {
                ui.add_space(4.0);
                if widgets::link(ui, tr(place.name)).clicked() {
                    open(&place.page);
                }
            }
        });
    }

    /// Who makes it: the name, the studio, and what they say.
    fn maker(&mut self, ui: &mut Ui) {
        let chinese = bae_ui::i18n::lang() == bae_ui::Lang::Zh;
        ui.horizontal(|ui| {
            match FACE {
                Some(file) => face(ui, &mut self.face, file),
                None => rim_light(ui, FACE_SIZE),
            }
            ui.add_space(2.0);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let name = MAKER[usize::from(!chinese)];
                    let name = egui::RichText::new(name).font(bold(ui, 14.0));
                    ui.label(name.color(color::TEXT_STRONG));
                    ui.label(dim(STUDIO));
                });
                ui.add(egui::Label::new(dim(tr(WISH)).font(theme::small())).wrap());
            });
        });
    }

    /// The group's name and number, beside its picture.
    fn group(&mut self, ui: &mut Ui) {
        let name = egui::RichText::new(tr(GROUP_NAME)).font(bold(ui, 12.5));
        ui.label(name.color(color::TEXT_STRONG));
        let scan = dim(tr("Scan the code with QQ, or click it."));
        ui.add(egui::Label::new(scan).wrap());
        ui.add_space(4.0);
        ui.label(tr("Group number: {number}").replace("{number}", links::QQ_GROUP));
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if dialog::button(ui, tr("Join the QQ Group"), 0.0).clicked() {
                open(links::JOIN_QQ_GROUP);
            }
            if dialog::button(ui, tr("Copy Number"), 0.0).clicked() {
                self.copy(ui, "group", links::QQ_GROUP.to_owned());
            }
            self.say_copied(ui, "group");
        });
    }

    fn copy(&mut self, ui: &Ui, what: &'static str, text: String) {
        ui.ctx().copy_text(text);
        self.copied = Some((what, ui.input(|i| i.time)));
    }

    fn say_copied(&self, ui: &mut Ui, what: &str) {
        let left = |(_, at): (&str, f64)| at + COPIED - ui.input(|i| i.time);
        if let Some(left) = self.copied.filter(|(w, _)| *w == what).map(left)
            && left > 0.0
        {
            ui.label(egui::RichText::new(tr("Copied")).color(color::TEXT_DIM));
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
    }

    /// The group's picture; a click opens the group in QQ.
    fn picture(&mut self, ui: &mut Ui) {
        if self.group.is_none() {
            let image = decoded(GROUP);
            let how = egui::TextureOptions::LINEAR;
            self.group = image.map(|i| ui.ctx().load_texture("bae.about.qq-group", i, how));
        }
        let (rect, resp) = ui.allocate_exact_size(egui::Vec2::splat(GROUP_SIZE), Sense::click());
        // (Whole pixels of the screen: a camera reads the dots better.)
        let ppp = ui.ctx().pixels_per_point();
        let corner = pos2(
            (rect.min.x * ppp).round() / ppp,
            (rect.min.y * ppp).round() / ppp,
        );
        let rect = Rect::from_min_size(corner, rect.size());
        let resp = resp.labeled(egui::WidgetType::Link, tr(GROUP_NAME));
        if let Some(texture) = &self.group {
            let all = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            ui.painter().image(texture.id(), rect, all, Color32::WHITE);
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            open(links::JOIN_QQ_GROUP);
        }
    }
}

fn decoded(file: &[u8]) -> Option<egui::ColorImage> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(file));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut pixels).ok()?;
    let size = [frame.width as usize, frame.height as usize];
    let pixels = pixels.get(..4 * size[0] * size[1])?;
    Some(egui::ColorImage::from_rgba_unmultiplied(size, pixels))
}

/// BAE's icon (`assets/icons/app/bae.svg`), sharp at any scale.
fn icon(ui: &mut Ui, side: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(side), Sense::hover());
    // The drawing is 824 wide, from 100 on.
    let unit = side / 824.0;
    let at = |x: f32, y: f32| rect.min + vec2(x - 100.0, y - 100.0) * unit;
    let (from, to) = (at(264.8, 709.76), at(759.2, 314.24));
    let (first, second) = (at(577.92, 709.76), at(446.08, 314.24));
    let p = ui.painter();
    p.rect_filled(rect, 185.0 * unit, Color32::from_rgb(0x1b, 0x1f, 0x2e));
    let grey = Color32::from_rgb(0x5c, 0x66, 0x84);
    for (end, handle) in [(from, first), (to, second)] {
        p.line_segment([end, handle], Stroke::new(18.128 * unit, grey));
        p.circle_filled(handle, 24.72 * unit, grey);
    }
    let curve = [from, first, second, to];
    p.add(egui::epaint::CubicBezierShape::from_points_stroke(
        curve,
        false,
        Color32::TRANSPARENT,
        Stroke::new(57.68 * unit, Color32::from_rgb(0xf4, 0xf1, 0xea)),
    ));
    for (middle, fill) in [
        (from, Color32::from_rgb(0xff, 0x8a, 0x3d)),
        (to, Color32::from_rgb(0x2f, 0xd2, 0xb8)),
    ] {
        let r = 70.04 * unit;
        let corners = [vec2(0.0, -r), vec2(r, 0.0), vec2(0.0, r), vec2(-r, 0.0)];
        let corners = corners.map(|d| middle + d).to_vec();
        p.add(egui::Shape::convex_polygon(corners, fill, Stroke::NONE));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bae_platform::Launch;
    use egui_kittest::kittest::Queryable as _;

    #[test]
    fn every_button_of_the_page_does_what_it_says() {
        #[derive(Default)]
        struct State {
            pressed: Vec<&'static str>,
        }
        let mut page = page();
        let mut h = egui_kittest::Harness::builder()
            .with_size(vec2(600.0, 760.0))
            .build_ui_state(
                move |ui, state: &mut State| state.pressed.extend(page(ui)),
                State::default(),
            );
        h.run();
        let _ = bae_platform::take_launches();
        let click = |h: &mut egui_kittest::Harness<'_, State>, label: &str| {
            h.get_by_label(label).click();
            h.run_steps(3);
        };
        let news = links::github_downloads(Some(bae_platform::VERSION));
        let mut places = crate::ui::downloads::places(None);
        let new_versions = ["Check for Updates...", "What's New"];
        // (Whose versions come from elsewhere is not sent to these.)
        if !bae_platform::SELF_UPDATE {
            for name in new_versions
                .into_iter()
                .chain(places.iter().map(|p| p.name))
            {
                assert!(h.query_by_label(tr(name)).is_none(), "{name}");
            }
            places.clear();
        }
        let license = tr("License: {license}").replace("{license}", "Apache-2.0");
        for (label, address) in [
            (license.as_str(), links::LICENSE.to_owned()),
            (tr("Join the QQ Group"), links::JOIN_QQ_GROUP.to_owned()),
        ]
        .into_iter()
        .chain((bae_platform::SELF_UPDATE).then_some((tr("What's New"), news)))
        .chain(
            [PAGES, PROJECT]
                .into_iter()
                .flatten()
                .map(|(name, _, address, _)| (tr(name), (*address).to_owned())),
        )
        .chain(places.into_iter().map(|place| (tr(place.name), place.page)))
        {
            click(&mut h, label);
            assert_eq!(
                bae_platform::take_launches(),
                [Launch::Open(address.into())],
                "{label}"
            );
        }
        let check = ("Check for Updates...", crate::updates::CHECK_NOW);
        for (label, request) in [("Report a Problem...", REPORT), ("Open Log Folder", LOGS)]
            .into_iter()
            .chain((bae_platform::SELF_UPDATE).then_some(check))
        {
            click(&mut h, tr(label));
            assert_eq!(h.state().pressed.last(), Some(&request), "{label}");
        }
        assert!(h.query_by_label(SYSTEMS).is_some());
        assert!(h.query_by_label(FULL_NAME).is_some());
        assert!(h.query_by_label(tr(INDEPENDENT)).is_some());
        assert!(h.query_by_label(tr("Copied")).is_none());
        click(&mut h, tr("Copy Number"));
        assert!(h.query_by_label(tr("Copied")).is_some());
    }

    /// A picture instead of the ball: it is read once, and small enough.
    #[test]
    fn there_is_a_place_for_a_face() {
        let mut texture = None;
        let mut h = egui_kittest::Harness::new_ui(move |ui| {
            face(ui, &mut texture, GROUP);
            assert_eq!(texture.as_ref().map(TextureHandle::size), Some([360, 360]));
        });
        h.run();
        assert!(FACE.is_none_or(|file| file.len() <= 40_000 && decoded(file).is_some()));
    }

    /// It is there, with its corners cut and its dots light on dark.
    #[test]
    fn the_picture_is_read() {
        let image = decoded(GROUP).unwrap();
        assert_eq!(image.size, [360, 360]);
        assert_eq!(image.pixels[0].a(), 0);
        let (dark, light) = (image[(180, 20)], image[(62, 25)]);
        assert!(light.g() > 150 && dark.g() < 60, "{dark:?} {light:?}");
        assert!(GROUP.len() < 30_000);
    }
}
