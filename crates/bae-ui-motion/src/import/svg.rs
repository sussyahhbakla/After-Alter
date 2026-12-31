//! SVG as editable Illustrator import commands (AE-PRJ-036). No resource loader.
use bae_interop_ai::{
    AiDocument, AiGroup, AiItem, AiLayer, AiPath, Artboard, ImportOptions, plan_import,
};
use bae_ui::{PanelContext, tr};
use bae_vector::{
    Brush, FillRule, Gradient, GradientKind, GradientStop, LineCap, LineJoin, Paint, PaintKind,
    Rgba, StrokeStyle,
};
use kurbo::{Affine, BezPath, Ellipse, Point, Rect, Shape};
use std::collections::{BTreeSet, HashMap};
use std::io::Read;
use std::path::PathBuf;

const LIMIT: usize = 2 << 20;
const LARGE: &str = "SVG is too large or deeply nested.";
const BAD: &str = "Invalid or unsupported SVG.";
const SKIP: &str = "Skipped SVG elements or attributes";
type Result<T> = std::result::Result<T, &'static str>;
type Node<'a> = roxmltree::Node<'a, 'a>;
type Style<'a> = HashMap<&'a str, &'a str>;

pub(super) fn import(cx: &mut PanelContext<'_>, paths: Vec<&PathBuf>) {
    let mut doc = AiDocument {
        name: "SVG".into(),
        ..Default::default()
    };
    let mut messages = Vec::new();
    for path in paths {
        let name = bae_import::file_name(path);
        let mut xml = String::new();
        let mut skipped = BTreeSet::new();
        let read = std::fs::File::open(path)
            .and_then(|f| f.take(LIMIT as u64 + 1).read_to_string(&mut xml))
            .map_err(|_| BAD);
        match read.and_then(|_| parse(&xml, &name, &mut skipped)) {
            Ok(board) => doc.artboards.push(board),
            Err(e) => messages.push(format!("{name} — {}", tr(e))),
        }
        if !skipped.is_empty() {
            messages.push(format!(
                "{name} — {}: {}",
                tr(SKIP),
                skipped.into_iter().collect::<Vec<_>>().join(", ")
            ));
        }
    }
    if !doc.artboards.is_empty() {
        if let [one] = doc.artboards.as_slice() {
            doc.name.clone_from(&one.name);
        }
        let options = ImportOptions {
            artboard_prims: false,
            ..Default::default()
        };
        match plan_import(&doc, cx.stage, &options) {
            Ok(plan) => cx.one_step_named("Import SVG", |cx| {
                for step in plan.batch.commands {
                    cx.invoke_with(&step.command, step.params);
                }
            }),
            Err(_) => messages.push(tr(BAD).to_owned()),
        }
    }
    if !messages.is_empty() {
        crate::dialogs::alert(cx, tr("Import SVG"), messages.join("\n"));
    }
}

fn number(s: &str) -> Result<f64> {
    let s = s.trim();
    let raw = s.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
    let factor = match &s[raw.len()..] {
        "" | "px" => 1.,
        "%" => 0.01,
        "in" => 96.,
        "cm" => 96. / 2.54,
        "mm" => 96. / 25.4,
        "pt" => 96. / 72.,
        "pc" | "em" => 16.,
        "ex" => 8.,
        _ => return Err(BAD),
    };
    let n = raw.parse::<f64>().map_err(|_| BAD)? * factor;
    (n.abs() <= 1e7).then_some(n).ok_or(BAD)
}
fn list(s: &str) -> Result<Vec<f64>> {
    s.split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|v| !v.is_empty())
        .map(number)
        .collect()
}
fn transform(s: &str) -> Result<Affine> {
    let mut m = Affine::IDENTITY;
    for part in s.trim().split_terminator(')') {
        let (op, args) = part.split_once('(').ok_or(BAD)?;
        let args = list(args)?;
        m *= match (
            op.trim_matches(|c: char| c.is_whitespace() || c == ','),
            args.as_slice(),
        ) {
            ("matrix", [a, b, c, d, x, y]) => Affine::new([*a, *b, *c, *d, *x, *y]),
            ("translate", [x]) => Affine::translate((*x, 0.)),
            ("translate", [x, y]) => Affine::translate((*x, *y)),
            ("scale", [v]) => Affine::scale(*v),
            ("scale", [x, y]) => Affine::scale_non_uniform(*x, *y),
            ("rotate", [d]) => Affine::rotate(d.to_radians()),
            ("rotate", [d, x, y]) => Affine::rotate_about(d.to_radians(), (*x, *y)),
            ("skewX", [d]) => Affine::skew(d.to_radians().tan(), 0.),
            ("skewY", [d]) => Affine::skew(0., d.to_radians().tan()),
            _ => return Err(BAD),
        };
    }
    Ok(m)
}

fn color(v: &str) -> Result<Rgba> {
    use vello_cpu::color::{Srgb, parse_color};
    let c = parse_color(v).map_err(|_| BAD)?.to_alpha_color::<Srgb>();
    Ok(c.components.map(|v| v.clamp(0., 1.)))
}

fn reference<'a>(n: Node<'a>) -> Option<&'a str> {
    n.attributes()
        .find(|a| a.name() == "href")?
        .value()
        .strip_prefix('#')
}

struct Reader<'a, 'b> {
    ids: HashMap<&'a str, Node<'a>>,
    css: Vec<(&'a str, &'a str)>,
    skipped: &'b mut BTreeSet<String>,
    budget: usize,
    view: Rect,
}

fn parse(xml: &str, name: &str, skipped: &mut BTreeSet<String>) -> Result<Artboard> {
    if xml.len() > LIMIT {
        return Err(LARGE);
    }
    let opts = roxmltree::ParsingOptions {
        nodes_limit: 16384,
        ..Default::default()
    };
    let doc = roxmltree::Document::parse_with_options(xml, opts).map_err(|_| BAD)?;
    let root = doc.root_element();
    if !root.has_tag_name("svg") {
        return Err(BAD);
    }
    let (size, view, m) = viewport(root, None, skipped)?;
    let mut r = Reader {
        ids: HashMap::new(),
        css: Vec::new(),
        skipped,
        budget: 100000,
        view,
    };
    read_nodes(&doc, &mut r)?;
    let mut layer = AiLayer::new(name);
    r.walk(root, m, &Style::new(), 0, &mut layer.items)?;
    if layer.items.is_empty() {
        return Err(BAD);
    }
    // The importer rounds artboards up. A converted physical length can
    // overshoot a whole pixel by an ulp (63.5 mm at 96 dpi is exactly 240 px).
    let size = size.map(|v| {
        if (v - v.round()).abs() < 1e-9 {
            v.round()
        } else {
            v
        }
    });
    let mut board = Artboard::new(name, size);
    board.layers.push(layer);
    Ok(board)
}
fn viewport(
    root: Node<'_>,
    parent: Option<Rect>,
    skipped: &mut BTreeSet<String>,
) -> Result<([f64; 2], Rect, Affine)> {
    let mut bounds = list(root.attribute("viewBox").unwrap_or("")).unwrap_or_default();
    if root.has_attribute("viewBox") && !matches!(bounds.as_slice(),[_,_,w,h] if *w>0. && *h>0.) {
        skipped.insert("viewBox".into());
        bounds.clear();
    }
    let mut dim = |k: &str, default: f64| {
        root.attribute(k).map_or(default, |v| match number(v) {
            Ok(p) if p > 0. && v.ends_with('%') => default * p,
            Ok(p) if p > 0. => p,
            _ => {
                skipped.insert(k.to_owned());
                default
            }
        })
    };
    let parent = parent.as_ref();
    let base = |i: usize, d| bounds.get(i).copied().unwrap_or(d);
    let a = dim("width", parent.map_or(base(2, 300.), Rect::width)).max(1.);
    let b = dim("height", parent.map_or(base(3, 150.), Rect::height)).max(1.);
    let [x, y, w, h] = bounds.try_into().unwrap_or([0., 0., a, b]);
    if a.max(b) > 30000. {
        return Err(LARGE);
    }
    let (mut sx, mut sy) = (a / w, b / h);
    let fit = root.attribute("preserveAspectRatio").unwrap_or("");
    if fit != "none" {
        let scale = if fit.ends_with("slice") {
            f64::max
        } else {
            f64::min
        };
        sx = scale(sx, sy);
        sy = sx;
    }
    let align =
        |lo: &str, hi: &str| (u8::from(!fit.contains(lo)) + u8::from(fit.contains(hi))) as f64 / 2.;
    let dx = (a - w * sx) * align("xMin", "xMax") - x * sx;
    let dy = (b - h * sy) * align("YMin", "YMax") - y * sy;
    let m = Affine::new([sx, 0., 0., sy, dx, dy]);
    Ok(([a, b], Rect::new(x, y, x + w, y + h), m))
}
fn read_nodes<'a>(doc: &'a roxmltree::Document<'a>, r: &mut Reader<'a, '_>) -> Result<()> {
    for n in doc.descendants().filter(|n| n.is_element()) {
        if n.ancestors().take(50).count() > 49 {
            return Err(LARGE);
        }
        let special = "pattern mask filter script text animate animateTransform animateMotion";
        if special.split_whitespace().any(|k| k == n.tag_name().name()) {
            r.skip(n.tag_name().name());
        }
        if let Some(id) = n.attribute("id") {
            r.ids.insert(id, n);
        }
        if n.has_tag_name("style") {
            for rule in n.text().unwrap_or("").split_terminator('}') {
                if let Some((selector, body)) = rule.split_once('{') {
                    for k in selector.split(',').map(str::trim) {
                        if k.is_empty() || k.contains([' ', ':', '>', '[']) {
                            r.skip("style");
                        } else {
                            r.css.push((k, body));
                        }
                    }
                }
            }
        }
        for a in n.attributes() {
            if a.name().starts_with("on")
                || matches!(a.name(), "mask" | "filter")
                || a.name() == "href" && !a.value().starts_with('#')
            {
                r.skip(a.name());
            }
        }
    }
    r.css
        .sort_by_key(|(k, _)| (k.starts_with('#'), k.starts_with('.')));
    Ok(())
}
impl<'a> Reader<'a, '_> {
    fn skip(&mut self, tag: &str) {
        self.skipped.insert(tag.chars().take(64).collect());
    }
    fn charge(&mut self, n: usize) -> Result<()> {
        self.budget = self.budget.checked_sub(n).ok_or(LARGE)?;
        Ok(())
    }
    fn style(&mut self, n: Node<'a>, parent: &Style<'a>) -> Result<Style<'a>> {
        let mut s = parent.clone();
        s.remove("opacity");
        s.remove("clip-path");
        for a in n.attributes() {
            let attrs = concat!(
                "fill stroke fill-opacity stroke-opacity stroke-width stroke-linecap ",
                "stroke-linejoin opacity color fill-rule stop-color stop-opacity display ",
                "stroke-dasharray stroke-dashoffset stroke-miterlimit visibility clip-path"
            );
            if a.value() != "inherit" && attrs.split_ascii_whitespace().any(|k| k == a.name()) {
                s.insert(a.name(), a.value());
            }
        }
        let classes = n.attribute("class").unwrap_or("");
        self.charge(8 + (self.css.len() + 1).saturating_mul(1 + classes.len()))?;
        for body in self
            .css
            .iter()
            .filter(|(k, _)| match k.as_bytes().first() {
                Some(b'.') => classes.split_whitespace().any(|c| c == &k[1..]),
                Some(b'#') => n.attribute("id") == Some(&k[1..]),
                _ => n.tag_name().name() == *k,
            })
            .map(|(_, b)| *b)
            .chain(n.attribute("style"))
        {
            self.budget = self.budget.checked_sub(body.len()).ok_or(LARGE)?;
            for decl in body.split(';') {
                if let Some((key, value)) = decl.split_once(':') {
                    if matches!(key.trim(), "mask" | "filter") {
                        self.skipped.insert(key.trim().to_owned());
                    }
                    let value = value.trim().trim_end_matches("!important").trim();
                    if value == "inherit" {
                        s.remove(key.trim());
                        if let Some(&v) = parent.get(key.trim()) {
                            s.insert(key.trim(), v);
                        }
                    } else {
                        s.insert(key.trim(), value);
                    }
                }
            }
        }
        Ok(s)
    }
}
mod drawing;

#[test]
fn svg_limits_and_references() {
    let bad = |s: &str| parse(s, "test", &mut BTreeSet::new()).is_err();
    assert!(bad("<!DOCTYPE svg [<!ENTITY x 'test'>]><svg>&x;</svg>"));
    assert!(bad("<svg><use id='a' href='#a'/></svg>"));
    assert!(bad(&" ".repeat(LIMIT + 1)));
    let nested = "<g>".repeat(49) + "<rect width='1' height='1'/>" + &"</g>".repeat(49);
    assert!(bad(&format!("<svg>{nested}</svg>")));
    let mut skipped = BTreeSet::new();
    let xml = "<svg viewBox='0 0 20 10' width='40' height='20'><style>.a{fill:url(#l);stroke:url(#r)}</style>
    <defs><linearGradient id='l'><stop/><stop offset='1' stop-color='red'/></linearGradient>
    <radialGradient id='r'><stop/><stop offset='1' stop-color='blue'/></radialGradient>
    <rect id='p' class='a' width='10' height='6'/><clipPath id='crop'><circle r='6'/></clipPath></defs>
    <g clip-path='url(#crop)'><use href='#p' x='4'/></g><text>skip</text><script/><use href='outside.svg#p'/></svg>";
    let board = parse(xml, "test", &mut skipped).unwrap();
    assert_eq!(board.size, [40., 20.]);
    for s in ["text", "script", "href", "use"] {
        assert!(skipped.contains(s));
    }
    let doc = AiDocument {
        artboards: vec![board],
        ..Default::default()
    };
    let plan = plan_import(&doc, &bae_model::Stage::new(), &ImportOptions::default()).unwrap();
    let steps = &plan.batch.commands;
    assert!(steps.iter().any(|c| c.params["prim_type"] == "Mask"));
    assert_eq!(plan.report.paths, 1);
    assert_eq!(plan.report.shape_layers, 1);
}

#[test]
fn svg_physical_pixels() {
    let xml = "<svg width='63.5mm' height='240.01px'><circle r='1'/></svg>";
    let board = parse(xml, "physical", &mut BTreeSet::new()).unwrap();
    assert_eq!(board.size, [240., 240.01]);
}

#[test]
fn svg_icon_library() {
    fn check(folder: &std::path::Path) -> usize {
        let mut count = 0;
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                count += check(&path);
            } else if path.extension().is_some_and(|e| e == "svg") {
                let xml = std::fs::read_to_string(&path).unwrap();
                parse(&xml, "icon", &mut BTreeSet::new())
                    .unwrap_or_else(|e| panic!("{path:?}: {e}"));
                count += 1;
            }
        }
        count
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons/spectrum");
    let count = check(&dir);
    eprintln!("Read {count} Spectrum icons");
    assert!(count > 0);
}

#[test]
fn svg_styles_and_partial_import() {
    let colors = "aliceblue;#f807;#aabbcc77;rgba(0,0,20,0.1);hsl(80 50% 30% / .7)";
    for s in colors.split(';') {
        assert!(color(s).is_ok(), "{s}");
    }
    let mut skipped = BTreeSet::new();
    let xml="<svg width='25.4mm' height='6pc'><defs><linearGradient id='a'><stop stop-color='red'/></linearGradient>
    <linearGradient id='b' href='#a'/></defs><style>circle,#ok{fill:url(#b)!important}</style>
    <svg x='1' viewBox='0 0 2 2'><rect rx='1' ry='.5' width='2' height='2'/></svg>
    <switch><rect width='2' height='1'/><bad/></switch>
    <path d='Mbad'/><rect fill='bad' width='3' height='3'/><circle id='ok' r='8'/></svg>";
    let board = parse(xml, "styles", &mut skipped).unwrap();
    assert!((board.size[0] - 96.).abs() < 1e-6 && board.size[1] == 96.);
    assert!(!skipped.contains("bad") && board.layers[0].items.len() == 3);
    assert!(skipped.contains("path") && skipped.contains("fill"));
}
