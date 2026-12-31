//! Expand selected pre-comp instances in a single transaction.
//! A parent null carries the original transform in layer time, including animated properties.

use std::collections::{BTreeSet, HashSet};

use bae_anim::LayerTiming;
use bae_model::{
    Command, CommandError, LayerKind, PrimPath, PrimType, PrimView, Stage, Time, Transaction, Value,
};
use schemars::JsonSchema;
use serde::Deserialize;

use crate::layer::{
    CreateLayer, CreateLayerParams, DeleteLayers, DeleteLayersParams, PasteLayers,
    PasteLayersParams, copy_layers, same_comp,
};
use crate::query;
use crate::util::{fail, set, write_attr};

pub struct Unprecompose;

#[derive(Deserialize, JsonSchema)]
pub struct UnprecomposeParams {
    /// Pre-comp layer instances in one composition.
    pub layers: Vec<PrimPath>,
    /// Accept listed visual and audio changes. Unsafe references still block the operation.
    #[serde(default)]
    pub allow_changes: bool,
    /// Closed, unqueued source comps eligible for removal if still unused.
    #[serde(default)]
    pub cleanup: Vec<PrimPath>,
}

#[derive(serde::Serialize, JsonSchema)]
pub struct Expanded {
    pub paths: Vec<PrimPath>,
    pub instances: usize,
    pub outside: usize,
    pub removed: usize,
}

/// A named warning or a reference/structural problem that consent cannot fix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub layer: PrimPath,
    pub property: Option<(PrimPath, String)>,
    pub reason: &'static str,
    pub blocking: bool,
}

impl Problem {
    pub fn subject(&self, stage: &Stage, label: impl FnOnce(&PrimPath, &str) -> String) -> String {
        let name = query::display_name_of(stage, &self.layer);
        match &self.property {
            Some((path, attr)) => {
                let property = label(path, attr);
                if path == &self.layer {
                    format!("{name} / {property}")
                } else {
                    format!(
                        "{name} / {} / {property}",
                        query::display_name_of(stage, path)
                    )
                }
            }
            None => name,
        }
    }
}

#[derive(Default)]
struct Report(Vec<Problem>);

impl Report {
    fn push(
        &mut self,
        layer: &PrimPath,
        property: Option<(PrimPath, String)>,
        reason: &'static str,
        blocking: bool,
    ) {
        let problem = Problem {
            layer: layer.clone(),
            property,
            reason,
            blocking,
        };
        if !self.0.contains(&problem) {
            self.0.push(problem);
        }
    }

    fn warn(&mut self, layer: &PrimPath, reason: &'static str) {
        self.push(layer, None, reason, false);
    }

    fn block(&mut self, layer: &PrimPath, reason: &'static str) {
        self.push(layer, None, reason, true);
    }
}

fn on(v: &PrimView<'_>, attr: &str) -> bool {
    v.value(attr).and_then(Value::as_bool) == Some(true)
}

fn different(v: &PrimView<'_>, attr: &str, default: &str) -> bool {
    v.value(attr)
        .and_then(Value::as_str)
        .is_some_and(|s| s != default)
}

fn parent(stage: &Stage, path: &PrimPath) -> Option<PrimPath> {
    stage.prim(path)?.value("parent")?.as_prim_ref().cloned()
}

fn animated(v: &PrimView<'_>, attr: &str) -> bool {
    v.attr(attr).is_some_and(|a| {
        !a.keyframes.is_empty() || a.expression.as_ref().is_some_and(|e| e.enabled)
    })
}

fn needs_transform(v: &PrimView<'_>) -> bool {
    let val = |name| query::static_value(v, name);
    val("transform:position") != val("transform:anchor_point")
        || val("transform:scale") != Some(Value::Vec3([100.; 3]))
        || on(v, "transform:separate_dimensions")
        || on(v, "three_d")
        || different(v, "auto_orient", "off")
        || v.value("parent").is_some()
        || v.attr_names()
            .into_iter()
            .any(|a| a.starts_with("transform:") && animated(v, a))
        || val("transform:rotation")
            .and_then(|v| v.as_f64())
            .unwrap_or_default()
            != 0.
}

fn check_layer(stage: &Stage, path: &PrimPath, source: &PrimPath, report: &mut Report) {
    let Some(v) = stage.prim(path) else {
        return;
    };
    let collapsed = on(&v, "collapse_transformation");
    let outer = query::layer_timing(stage, path);
    // Reversing [in, out) would need (out, in]. Sorting the endpoints changes
    // both boundary frames. A normal layer cannot express those open ends.
    if outer.stretch_percent() < 0. {
        report.warn(
            path,
            "Reversed pre-comp timing changes which boundary frames are visible.",
        );
    }
    let opacity = v
        .value("transform:opacity")
        .and_then(Value::as_f64)
        .unwrap_or(100.);
    let matte = different(&v, "track_matte", "none") || v.value("track_matte_layer").is_some();
    if query::is_locked(stage, path) {
        report.block(path, "The pre-comp layer is locked.");
    }
    for (changed, why) in [
        (
            !crate::effect::effects_of(stage, path).is_empty(),
            "Effects apply to the combined image.",
        ),
        (
            bae_model::layer_styles::effective_styles(stage, path).is_some(),
            "Layer styles apply to the combined image.",
        ),
        (
            different(&v, "blend_mode", "normal") || on(&v, "preserve_transparency"),
            "Blending depends on the combined image.",
        ),
        (matte, "A track matte clips the combined image."),
        (
            v.attr_names().into_iter().any(|a| {
                a.starts_with(bae_model::essential::OVERRIDE_PREFIX)
                    && (v.value(a).is_some() || animated(&v, a))
            }),
            "Essential Properties override the source composition.",
        ),
        (
            animated(&v, "audio:levels")
                || v.value("audio:levels")
                    .is_some_and(|levels| levels != &Value::Vec2([0.; 2])),
            "Audio levels apply to the entire pre-comp.",
        ),
        (
            query::is_remapped(stage, path),
            "Time remapping changes the source time.",
        ),
        (
            opacity != 100. || animated(&v, "transform:opacity"),
            "Group opacity cannot be applied to overlapping layers separately.",
        ),
        (
            on(&v, "three_d") && !collapsed,
            "A 3D layer requires Collapse Transformations.",
        ),
        (
            on(&v, "adjustment_layer") || different(&v, "frame_blending", "off"),
            "Layer switches change how this group renders.",
        ),
    ] {
        if changed {
            report.warn(path, why);
        }
    }
    if stage
        .prim(source)
        .is_some_and(|v| on(&v, "preserve_frame_rate"))
    {
        report.warn(path, "The source composition preserves its own frame rate.");
    }
    let blur = on(&v, "motion_blur")
        && query::owning_comp(stage, path)
            .and_then(|c| stage.prim(&c))
            .is_some_and(|c| on(&c, "motion_blur"));
    let inner = query::comp_layers(stage, source);
    if inner.is_empty() {
        report.block(path, "The source composition is empty.");
    }
    for l in &inner {
        let Some(child) = stage.prim(l) else {
            continue;
        };
        let group = matches!(
            query::layer_kind(stage, l).as_deref(),
            Some("adjustment" | "camera" | "light")
        ) || on(&child, "adjustment_layer")
            || on(&child, "preserve_transparency")
            || different(&child, "blend_mode", "normal");
        if !collapsed && on(&child, "three_d") {
            report.warn(l, "A 3D layer requires Collapse Transformations.");
        }
        if group || on(&child, "guide") {
            report.warn(
                l,
                "This layer depends on the source composition's rendering context.",
            );
        }
        if blur
            && !matches!(
                query::layer_kind(stage, l).as_deref(),
                Some("null" | "audio" | "camera" | "light")
            )
            && v.value("enabled") != Some(&Value::Bool(false))
            && child.value("enabled") != Some(&Value::Bool(false))
            && !on(&child, "motion_blur")
            && child.attr_names().into_iter().any(|name| {
                name.starts_with("transform:")
                    && name != "transform:opacity"
                    && child.attr(name).is_some_and(|a| {
                        a.expression.as_ref().is_some_and(|e| e.enabled)
                            || a.keyframes
                                .values()
                                .zip(a.keyframes.values().skip(1))
                                .any(|(x, y)| x.value != y.value)
                    })
            })
        {
            report.warn(l, "This moving layer will gain motion blur.");
        }
        if on(&child, "solo") {
            report.warn(l, "Solo would change which layers are visible.");
        }
        let stretch =
            outer.stretch_percent() * query::layer_timing(stage, l).stretch_percent() / 100.;
        if !(1.0..=9900.0).contains(&stretch.abs()) {
            report.block(l, "Combined time stretch is outside the supported range.");
        }
    }
}

/// Check in the source comp's coordinates, including parents. The pre-comp's
/// own transform moves the clipped result and cannot undo the original crop.
fn check_crop(stage: &Stage, source: &query::CompInfo, report: &mut Report) {
    use bae_anim::glam::DVec3;
    let mut times = BTreeSet::from([Time::ZERO]);
    let mut drawable = false;
    for path in query::comp_layers(stage, &source.path) {
        let Some(v) = stage.prim(&path) else { continue };
        let timing = query::layer_timing(stage, &path);
        let start = timing.in_point.min(timing.out_point);
        let end = timing.in_point.max(timing.out_point);
        times.insert(start.max(Time::ZERO));
        if end > Time::ZERO && end < source.duration {
            times.insert(Time(end.0 - 1));
        }
        // A null's keys can take its children past an edge, too.
        for name in v
            .attr_names()
            .into_iter()
            .filter(|n| n.starts_with("transform:"))
        {
            if let Some(attr) = v.attr(name) {
                let last = Time(end.min(source.duration).0.saturating_sub(1));
                if start < last {
                    times.extend(
                        attr.keyframes
                            .keys()
                            .map(|t| timing.comp_time(*t).clamp(start, last)),
                    );
                }
            }
        }
        drawable |= match v.value("kind").and_then(Value::as_str) {
            Some("shape") => path
                .child(query::CONTENTS)
                .is_ok_and(|p| stage.has_prim(&p)),
            Some("null" | "audio" | "light" | "camera") => false,
            _ => true,
        };
    }
    if !drawable {
        return;
    }
    let times: Vec<_> = times
        .into_iter()
        .filter(|t| *t >= Time::ZERO && *t < source.duration)
        .collect();
    // Bound the work on a long animation, retaining the first and last samples.
    let samples = times.len().min(32);
    let mut evaluator = bae_anim::Evaluator::new();
    let mut warned = HashSet::new();
    for i in 0..samples {
        let t = times[i * (times.len() - 1) / (samples - 1).max(1)];
        let Ok(comp) = evaluator.evaluate_comp(stage, &source.path, t) else {
            continue;
        };
        for layer in &comp.layers {
            if !layer.visible
                || matches!(layer.kind, LayerKind::Null | LayerKind::Audio)
                || warned.contains(&layer.path)
            {
                continue;
            }
            let [x, y, w, h] = bae_anim::layer_source_rect(&comp, layer, true);
            if w <= 0. || h <= 0. {
                continue;
            }
            let outside = |[u, v]: [f64; 2]| {
                let p = layer.world_matrix.transform_point3(DVec3::new(u, v, 0.));
                const EPS: f64 = 1e-6;
                p.x < -EPS
                    || p.y < -EPS
                    || p.x > f64::from(comp.width) + EPS
                    || p.y > f64::from(comp.height) + EPS
            };
            if [[x, y], [x + w, y], [x, y + h], [x + w, y + h]]
                .into_iter()
                .any(outside)
            {
                warned.insert(layer.path.clone());
                report.warn(
                    &layer.path,
                    "Content outside the source composition may become visible.",
                );
            }
        }
    }
}

fn check_format(stage: &Stage, path: &PrimPath, source: &query::CompInfo, report: &mut Report) {
    let Some(parent) = query::owning_comp(stage, path).and_then(|c| query::comp_info(stage, &c))
    else {
        return;
    };
    if (parent.width, parent.height) != (source.width, source.height) {
        report.warn(path, "The compositions have different dimensions.");
    }
    if parent.pixel_aspect != source.pixel_aspect {
        report.warn(path, "The compositions have different pixel aspect ratios.");
    }
    if parent.frame_rate != source.frame_rate {
        report.warn(path, "The compositions have different frame rates.");
    }
}

/// Expressions copied from the source keep their own properties. Expressions
/// left behind must never silently lose a link to the deleted instance.
#[derive(Default)]
struct Expressions {
    sources: HashSet<PrimPath>,
    retimed: HashSet<PrimPath>,
    parents: HashSet<PrimPath>,
    names: HashSet<String>,
    indices: HashSet<usize>,
    dynamic_comp: bool,
}

impl Expressions {
    fn check(&mut self, stage: &Stage, path: &PrimPath, attr: &str, text: &str, out: &mut Report) {
        use bae_anim::ExpressionToken;
        let Some(comp) = query::owning_comp(stage, path) else {
            return;
        };
        let mut layers = false;
        let mut context = false;
        let mut other_comp = false;
        let mut time = false;
        let mut direct = false;
        let mut numbered = false;
        let tokens: Vec<_> = bae_anim::expression_tokens(text)
            .into_iter()
            .filter(|(_, kind)| *kind != ExpressionToken::Comment)
            .map(|(range, _)| &text[range])
            .collect();
        for (i, &token) in tokens.iter().enumerate() {
            match token {
                "layer" | "layers" => {
                    layers = true;
                    // Inspect only the argument. Effect names and comments are not layer names.
                    match &tokens[i + 1..] {
                        ["(", arg, ")", ..] | ["[", arg, "]", ..] => {
                            let name = serde_json::from_str::<String>(arg).ok().or_else(|| {
                                arg.strip_prefix('\'')?
                                    .strip_suffix('\'')
                                    .map(str::to_owned)
                            });
                            if let Some(name) = name {
                                direct |= self.names.contains(&name);
                            } else {
                                numbered = true;
                                direct |= arg.parse::<f64>().is_ok_and(|n| {
                                    n.fract() == 0. && self.indices.contains(&(n as usize))
                                });
                            }
                        }
                        _ => numbered = true,
                    }
                }
                "comp" => {
                    other_comp = true;
                    self.dynamic_comp |= !matches!(&tokens[i + 1..], ["(", name, ")", ..] if name.starts_with(['\'', '"']) && !name.contains('\\'));
                }
                "index" | "parent" | "hasParent" | "thisComp" | "numLayers" | "marker"
                | "activeCamera" => context = true,
                "time" => time = true,
                _ => {}
            }
        }
        let moving = self.sources.contains(&comp);
        let retimed = time && self.retimed.contains(&comp);
        let external = self.parents.contains(&comp) || (other_comp && !moving);
        let blocking = external && direct;
        if !(external && (direct || numbered)
            || moving && (layers || other_comp || context || retimed))
        {
            return;
        }
        let layer = query::owning_layer(stage, path).unwrap_or_else(|| path.clone());
        let why = if blocking {
            "An expression references the selected layer and cannot be redirected."
        } else if external && numbered {
            "This expression looks up layers by number. Layer numbers change after expansion."
        } else if retimed {
            "An expression uses time in a shifted or stretched composition."
        } else {
            "An expression depends on another layer, a composition, an index or a marker."
        };
        out.push(&layer, Some((path.clone(), attr.to_owned())), why, blocking);
    }
}

/// Check every selected instance before making any change. Never delete an unresolved reference.
pub fn problems(stage: &Stage, layers: &[PrimPath]) -> Vec<Problem> {
    inspect(stage, layers, &mut BTreeSet::new())
}

fn inspect(stage: &Stage, layers: &[PrimPath], cleanup: &mut BTreeSet<PrimPath>) -> Vec<Problem> {
    let mut report = Report::default();
    let mut expressions = Expressions::default();
    let mut checked_crops = HashSet::new();
    for path in layers {
        let Some(source) = query::precomp_source(stage, path) else {
            report.block(path, "Select pre-comp layers only.");
            continue;
        };
        check_layer(stage, path, &source, &mut report);
        if let Some(info) = query::comp_info(stage, &source) {
            check_format(stage, path, &info, &mut report);
            if stage
                .prim(path)
                .is_some_and(|v| !on(&v, "collapse_transformation"))
                && checked_crops.insert(source.clone())
            {
                check_crop(stage, &info, &mut report);
            }
        }
        let timing = query::layer_timing(stage, path);
        if timing.start_time != Time::ZERO || timing.stretch_percent() != 100. {
            expressions.retimed.insert(source.clone());
        }
        expressions.sources.insert(source);
        expressions
            .names
            .insert(query::display_name_of(stage, path));
        if let Some(comp) = query::owning_comp(stage, path) {
            expressions.parents.insert(comp);
        }
    }
    // Only actual sources can be removed. Recheck all live references in this transaction.
    cleanup.retain(|p| expressions.sources.contains(p) && !expressions.parents.contains(p));
    for comp in &expressions.parents {
        let stack = query::comp_layers(stage, comp);
        for (i, layer) in stack.iter().enumerate() {
            if layers.contains(layer) {
                expressions.indices.insert(i + 1);
            }
        }
        for pair in stack.windows(2) {
            if layers.contains(&pair[0])
                && let Some(v) = stage.prim(&pair[1])
                && different(&v, "track_matte", "none")
                && v.value("track_matte_layer").is_none()
            {
                report.block(
                    &pair[1],
                    "This layer uses the selected layer as a track matte.",
                );
            }
        }
    }
    let mut todo = vec![PrimPath::root()];
    while let Some(path) = todo.pop() {
        todo.extend(stage.children(&path));
        let Some(v) = stage.prim(&path) else {
            continue;
        };
        for r in v.references() {
            cleanup.retain(|s| !s.is_prefix_of(&r.prim));
        }
        if v.is_a(&PrimType::MASK)
            && let Some(owner) = layers.iter().find(|l| l.is_ancestor_of(&path))
        {
            report.warn(owner, "Masks clip the combined image.");
        }
        for name in v.attr_names() {
            let Some(attr) = v.attr(name) else {
                continue;
            };
            if let Some(expr) = &attr.expression {
                if expr.source.contains("comp") {
                    cleanup.retain(|s| !expr.source.contains(&query::display_name_of(stage, s)));
                }
                if expr.enabled {
                    expressions.check(stage, &path, name, &expr.source, &mut report);
                }
            }
            for value in attr
                .value
                .iter()
                .chain(attr.keyframes.values().map(|k| &k.value))
            {
                let Some(target) = value.as_prim_ref() else {
                    continue;
                };
                if name != "source" || !layers.contains(&path) {
                    cleanup.retain(|s| s.is_prefix_of(&path) || !s.is_prefix_of(target));
                }
                if !layers.iter().any(|l| l.is_prefix_of(target)) {
                    continue;
                }
                match name {
                    "parent" if layers.contains(target) && query::is_layer(stage, &path) => {}
                    "track_matte_layer" => report.block(
                        &path,
                        "This layer uses the selected layer as a track matte.",
                    ),
                    _ => {
                        let layer =
                            query::owning_layer(stage, &path).unwrap_or_else(|| path.clone());
                        report.push(
                            &layer,
                            Some((path.clone(), name.to_owned())),
                            "A property references the selected layer.",
                            true,
                        );
                    }
                }
            }
        }
    }
    if expressions.dynamic_comp {
        cleanup.clear();
    }
    report.0
}

fn timings(
    tx: &mut Transaction<'_>,
    path: &PrimPath,
    inner: LayerTiming,
    outer: LayerTiming,
) -> Result<bool, CommandError> {
    // Attribute keys, including time remap, are already in the child's local time.
    let low = outer.in_point.min(outer.out_point);
    let high = outer.in_point.max(outer.out_point);
    let original = [inner.in_point, inner.out_point].map(|t| outer.comp_time(t));
    let clipped = original.map(|t| t.clamp(low, high));
    let outside = clipped[0] == clipped[1];
    let [start, end] = if outside { original } else { clipped };
    set(
        tx,
        path,
        "start_time",
        Value::Time(outer.comp_time(inner.start_time)),
    )?;
    set(tx, path, "in_point", Value::Time(start))?;
    set(tx, path, "out_point", Value::Time(end))?;
    set(
        tx,
        path,
        "stretch",
        Value::Float(outer.stretch_percent() * inner.stretch_percent() / 100.),
    )?;
    Ok(outside)
}

fn carrier(
    tx: &mut Transaction<'_>,
    comp: &PrimPath,
    path: &PrimPath,
) -> Result<Option<PrimPath>, CommandError> {
    let stage = tx.stage();
    let layer = stage.require_prim(path)?;
    let stack = query::comp_layers(stage, comp);
    let children: Vec<_> = stack
        .iter()
        .filter(|l| parent(stage, l).as_ref() == Some(path))
        .cloned()
        .collect();
    let marked = !crate::markers::markers_of(stage, path).is_empty();
    if children.is_empty() && !needs_transform(&layer) && !marked {
        return Ok(None);
    }
    let mut params = CreateLayerParams::with_source(comp, LayerKind::Null, path, Time::ZERO);
    params.source = None;
    params.index = stack.iter().position(|l| l == path);
    let name = query::display_name_of(stage, path);
    let suffix = crate::names::localized("Pre-comp Transform");
    params.name = Some(format!("{name} · {suffix}"));
    let attrs: Vec<_> = layer
        .attr_names()
        .into_iter()
        .filter(|a| {
            (a.starts_with("transform:") && *a != "transform:opacity")
                || matches!(
                    *a,
                    "parent"
                        | "three_d"
                        | "start_time"
                        | "stretch"
                        | "in_point"
                        | "out_point"
                        | "auto_orient"
                        | "markers_locked"
                )
        })
        .filter_map(|a| Some((a.to_owned(), layer.attr(a)?.clone())))
        .collect();
    let null = CreateLayer.run(tx, params)?.path;
    // The null's generated position is not the fallback of an imported layer.
    write_attr(tx, &null, "transform:position", Default::default())?;
    for (name, attr) in attrs {
        write_attr(tx, &null, &name, attr)?;
    }
    set(tx, &null, "label", Value::Int(9))?;
    crate::markers::copy_source_markers(tx, &null, path)?;
    for child in children {
        tx.allow_locked(|tx| set(tx, &child, "parent", Value::PrimRef(null.clone())))?;
    }
    Ok(Some(null))
}

impl Command for Unprecompose {
    type Params = UnprecomposeParams;
    type Output = Expanded;
    const ID: &'static str = "layer.unprecompose";
    const TITLE: &'static str = "Un-precompose";
    const DESCRIPTION: &'static str = "Expand selected pre-comp instances in place and optionally remove unused sources. Report changes to picture or sound unless allow_changes is true. Unresolved references always block expansion.";

    fn run(&self, tx: &mut Transaction<'_>, p: Self::Params) -> Result<Expanded, CommandError> {
        let stage = tx.stage();
        let comp = same_comp(stage, &p.layers)?;
        let mut cleanup = p.cleanup.into_iter().collect();
        let problems = inspect(stage, &p.layers, &mut cleanup);
        if problems
            .iter()
            .any(|issue| issue.blocking || !p.allow_changes)
        {
            let lines = problems
                .iter()
                .map(|p| {
                    format!(
                        "{} — {}",
                        p.subject(stage, |_, name| name.to_owned()),
                        p.reason
                    )
                })
                .collect::<Vec<_>>();
            return Err(fail(lines.join("\n")));
        }
        let selected: HashSet<_> = p.layers.iter().collect();
        let instances: Vec<_> = query::comp_layers(stage, &comp)
            .into_iter()
            .filter(|l| selected.contains(l))
            .collect();
        let mut paths = Vec::new();
        let mut outside = 0;
        for path in &instances {
            let stage = tx.stage();
            let source = query::precomp_source(stage, path)
                .ok_or_else(|| fail("missing source composition"))?;
            let originals = query::comp_layers(stage, &source);
            let outer = query::layer_timing(stage, path);
            let v = stage.require_prim(path)?;
            let mute = v.value("audio_enabled").and_then(Value::as_bool) == Some(false);
            let hide = v.value("enabled").and_then(Value::as_bool) == Some(false);
            let switches = ["solo", "motion_blur", "guide", "shy"].map(|a| (a, on(&v, a)));
            let layers = copy_layers(stage, &originals, Time::ZERO);
            let null = carrier(tx, &comp, path)?;
            let pasted = PasteLayers.run(
                tx,
                PasteLayersParams {
                    comp: comp.clone(),
                    layers,
                    above: Some(path.clone()),
                    time: None,
                },
            )?;
            for (original, copy) in originals.iter().zip(&pasted.paths) {
                let inner = query::layer_timing(tx.stage(), original);
                let hidden = timings(tx, copy, inner, outer)?;
                outside += usize::from(hidden);
                for (attr, flag) in switches {
                    if flag || attr == "solo" {
                        let value = flag || on(&tx.stage().require_prim(original)?, attr);
                        set(tx, copy, attr, Value::Bool(value))?;
                    }
                }
                if let Some(null) = &null
                    && parent(tx.stage(), copy).is_none()
                {
                    set(tx, copy, "parent", Value::PrimRef(null.clone()))?;
                }
                if hide || hidden {
                    set(tx, copy, "enabled", Value::Bool(false))?;
                }
                if mute || hidden {
                    set(tx, copy, "audio_enabled", Value::Bool(false))?;
                }
            }
            paths.extend(pasted.paths);
        }
        DeleteLayers.run(
            tx,
            DeleteLayersParams {
                layers: instances,
                time: Time::ZERO,
            },
        )?;
        let removed = crate::cleanup::delete(tx, cleanup.into_iter().collect())?;
        Ok(Expanded {
            paths,
            instances: selected.len(),
            outside,
            removed,
        })
    }
}
