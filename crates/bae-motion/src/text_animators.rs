//! Text animator commands for the UI (AE Animation > Animate Text, the Timeline's
//! Animate / Add menus): `text.animate`, `text.add_selector`,
//! `text.remove_animators`. Each is one undo step; they build on bae-model's
//! `text.create_animator` (#260).

use bae_model::ColdSort as _;
use bae_model::commands::{
    CreatePrim, CreatePrimParams, CreateTextAnimator, CreateTextAnimatorParams, PathOutput,
};
use bae_model::font_axis::{self, Axis};
use bae_model::schema::TEXT_AXIS_PREFIX;
use bae_model::{Command, CommandError, PrimPath, PrimType, Time, Transaction, Value};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::query;
use crate::util::{fail, set};

/// The `animators` folder of a text layer.
pub const ANIMATORS: &str = "animators";

/// Animator properties by AE's Animate Text item: (attribute, the value AE
/// adds it with). Skew comes with Skew Axis; All Transform Properties is AE's
/// seven.
pub fn animator_properties(property: &str) -> Option<Vec<(&'static str, Value)>> {
    let one = |attr: &'static str, v: Value| Some(vec![(attr, v)]);
    let skew = || {
        vec![
            ("animator:skew", Value::Float(0.0)),
            ("animator:skew_axis", Value::Float(0.0)),
        ]
    };
    // AE adds colours as red.
    let red = Value::Color([1.0, 0.0, 0.0, 1.0]);
    match property {
        "anchor_point" => one("animator:anchor_point", Value::Vec3([0.0; 3])),
        "position" => one("animator:position", Value::Vec3([0.0; 3])),
        "scale" => one("animator:scale", Value::Vec3([100.0; 3])),
        "skew" => Some(skew()),
        "rotation" | "rotation_z" => one("animator:rotation", Value::Float(0.0)),
        "rotation_x" => one(TURNS[0], Value::Float(0.0)),
        "rotation_y" => one(TURNS[1], Value::Float(0.0)),
        "opacity" => one("animator:opacity", Value::Float(100.0)),
        "all_transform" => {
            let mut all = vec![
                ("animator:anchor_point", Value::Vec3([0.0; 3])),
                ("animator:position", Value::Vec3([0.0; 3])),
                ("animator:scale", Value::Vec3([100.0; 3])),
            ];
            all.extend(skew());
            all.extend([
                ("animator:rotation", Value::Float(0.0)),
                ("animator:opacity", Value::Float(100.0)),
            ]);
            Some(all)
        }
        "fill_rgb" => one("animator:fill_color", red),
        "fill_hue" => one("animator:fill_hue", Value::Float(0.0)),
        "fill_saturation" => one("animator:fill_saturation", Value::Float(0.0)),
        "fill_brightness" => one("animator:fill_brightness", Value::Float(0.0)),
        "fill_opacity" => one("animator:fill_opacity", Value::Float(100.0)),
        "stroke_rgb" => one("animator:stroke_color", red),
        "stroke_hue" => one("animator:stroke_hue", Value::Float(0.0)),
        "stroke_saturation" => one("animator:stroke_saturation", Value::Float(0.0)),
        "stroke_brightness" => one("animator:stroke_brightness", Value::Float(0.0)),
        "stroke_opacity" => one("animator:stroke_opacity", Value::Float(100.0)),
        "stroke_width" => one("animator:stroke_width", Value::Float(0.0)),
        // AE adds Tracking Type with it.
        "tracking" => Some(vec![
            (
                "animator:tracking_type",
                Value::Enum("before_and_after".into()),
            ),
            ("animator:tracking", Value::Float(0.0)),
        ]),
        "tracking_type" => one(
            "animator:tracking_type",
            Value::Enum("before_and_after".into()),
        ),
        "line_spacing" => one("animator:line_spacing", Value::Vec2([0.0; 2])),
        // AE adds Line Anchor at 50 % (tracking centred on each line).
        "line_anchor" => one("animator:line_anchor", Value::Float(50.0)),
        // AE adds Character Alignment and Range with either character
        // property.
        "character_offset" | "character_value" => Some(vec![
            (
                "animator:character_alignment",
                Value::Enum("left_or_top".into()),
            ),
            (
                "animator:character_range",
                Value::Enum("preserve_case_digits".into()),
            ),
            if property == "character_offset" {
                ("animator:character_offset", Value::Float(0.0))
            } else {
                ("animator:character_value", Value::Float(0.0))
            },
        ]),
        "blur" => one("animator:blur", Value::Vec2([0.0; 2])),
        _ => None,
    }
}

/// What Per-character 3D adds to an animator with Rotation.
pub(crate) const TURNS: [&str; 2] = ["animator:rotation_x", "animator:rotation_y"];

const ANIMATOR: &str = "Animator";

fn numbered(n: u32) -> String {
    format!("{} {n}", crate::names::localized(ANIMATOR))
}

/// The name of a new animator on `layer`: the one after the highest number there (AE), in the
/// language new items are named in.
pub fn next_name(stage: &bae_model::Stage, layer: &PrimPath) -> String {
    let number = |animator: &PrimPath| -> Option<u32> {
        let name = shown_name(stage, animator);
        let n = name.strip_prefix(crate::names::localized(ANIMATOR))?;
        n.strip_prefix(' ')?.parse().ok()
    };
    let there = animators_of(stage, layer);
    numbered(there.iter().filter_map(number).max().unwrap_or(0) + 1)
}

/// The name of `animator` in the Timeline. (Those the window made before 0.2.12 have none of
/// their own: they go by their place.)
pub fn shown_name(stage: &bae_model::Stage, animator: &PrimPath) -> String {
    let named = stage
        .prim(animator)
        .and_then(|v| query::static_value(&v, "name"));
    if let Some(name) = named
        .as_ref()
        .and_then(Value::as_str)
        .filter(|n| !n.is_empty())
    {
        return name.to_owned();
    }
    let layer = query::owning_layer(stage, animator);
    let place = layer.and_then(|l| animators_of(stage, &l).iter().position(|a| a == animator));
    place.map_or_else(|| animator.name().to_owned(), |i| numbered(i as u32 + 1))
}

/// The animators of a text layer, in order.
pub fn animators_of(stage: &bae_model::Stage, layer: &PrimPath) -> Vec<PrimPath> {
    layer
        .child(ANIMATORS)
        .map(|f| {
            stage
                .children(&f)
                .into_iter()
                .filter(|p| {
                    stage
                        .prim(p)
                        .is_some_and(|v| v.is_a(&PrimType::TEXT_ANIMATOR))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The selectors of an animator, in order.
pub fn selectors_of(stage: &bae_model::Stage, animator: &PrimPath) -> Vec<PrimPath> {
    stage
        .children(animator)
        .into_iter()
        .filter(|p| {
            stage
                .prim(p)
                .is_some_and(|v| v.is_a(&PrimType::TEXT_SELECTOR))
        })
        .collect()
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct AnimatorsOutput {
    /// The animators that got the property (new or given).
    pub animators: Vec<PrimPath>,
}

// ---------------------------------------------------------------------------

pub struct AnimateText;

#[derive(Deserialize, JsonSchema)]
pub struct AnimateTextParams {
    /// Text layers: each gets a new animator (with a Range Selector) holding the
    /// property. Ignored when `animator` is given.
    #[serde(default)]
    pub layers: Vec<PrimPath>,
    /// Add the property to this animator instead (the animator's Add menu).
    #[serde(default)]
    pub animator: Option<PrimPath>,
    /// `font_axes`: the variable font axes (OpenType tags such as `wght`) to
    /// animate (Animate Text > Variable Font Axes). Each becomes
    /// `animator:font_axis:<tag>`, the number the axis goes to (a weight of 700),
    /// beginning with where the text's font is; it stays between the font's least
    /// and greatest. (`animator:axis:<tag>` of projects of BAE up to 0.2.11 is an
    /// offset from there: it can be changed, new ones are not made.)
    #[serde(default)]
    pub axes: Vec<String>,
    /// anchor_point, position, scale, skew, rotation (under Per-character 3D all three),
    /// rotation_x, rotation_y, rotation_z (that one alone), opacity, all_transform,
    /// fill_rgb / fill_hue / fill_saturation / fill_brightness / fill_opacity,
    /// the same for stroke_, stroke_width, tracking, line_spacing or blur.
    pub property: String,
}

impl Command for AnimateText {
    type Params = AnimateTextParams;
    type Output = AnimatorsOutput;
    const ID: &'static str = "text.animate";
    const TITLE: &'static str = "Animate Text";
    const DESCRIPTION: &'static str = "Animate a text property: a new animator with a Range Selector on each text layer (AE Animation > Animate Text), or the property added to an existing animator (its Add menu).";

    fn run(
        &self,
        tx: &mut Transaction<'_>,
        p: Self::Params,
    ) -> Result<AnimatorsOutput, CommandError> {
        let props: Vec<(String, Value)> = if p.property == "font_axes" {
            if p.axes.is_empty() {
                return Err(fail("no font axes to animate"));
            }
            for tag in &p.axes {
                if tag.len() != 4 || !tag.is_ascii() {
                    return Err(fail(format!("`{tag}` is not a font axis tag")));
                }
            }
            // (Its number is each layer's own: `add_axis`.)
            Vec::new()
        } else {
            animator_properties(&p.property)
                .ok_or_else(|| fail(format!("unknown text animator property `{}`", p.property)))?
                .into_iter()
                .map(|(a, v)| (a.to_owned(), v))
                .collect()
        };
        // AE animates at most 8 font axes per text layer.
        let layers: Vec<PrimPath> = match &p.animator {
            Some(a) => query::owning_layer(tx.stage(), a).into_iter().collect(),
            None => p.layers.clone(),
        };
        // Asked before anything is made: a font that has no such axis has nothing to animate.
        let axes = match p.property == "font_axes" {
            true => (layers.iter())
                .map(|layer| axes_of(tx.stage(), layer, &p.axes))
                .collect::<Result<Vec<_>, _>>()?,
            false => Vec::new(),
        };
        for layer in &layers {
            let mut tags: Vec<String> = animators_of(tx.stage(), layer)
                .iter()
                .filter_map(|a| tx.stage().prim(a))
                .flat_map(|v| {
                    v.attr_names()
                        .into_iter()
                        .filter_map(|n| {
                            let new = n.strip_prefix(font_axis::PREFIX);
                            new.or(n.strip_prefix(TEXT_AXIS_PREFIX)).map(str::to_owned)
                        })
                        .collect::<Vec<_>>()
                })
                .collect();
            tags.extend(p.axes.iter().cloned());
            tags.cold_sort();
            tags.dedup();
            if tags.len() > font_axis::MOST {
                return Err(fail(
                    "This text layer has reached the maximum supported number of animated variable font axes (8).",
                ));
            }
        }
        let animators = match p.animator {
            Some(a) => vec![a],
            None => {
                let mut out = Vec::new();
                for layer in &p.layers {
                    out.push(new_animator(tx, layer)?);
                }
                out
            }
        };
        for (i, a) in animators.iter().enumerate() {
            crate::util::ensure_unlocked(tx.stage(), [a])?;
            for (tag, axis, at) in axes.get(i).into_iter().flatten() {
                add_axis(tx, a, tag, axis.clone(), *at)?;
            }
            // Per-character 3D: Rotation comes as X, Y and Z Rotation (AE).
            let mut props = props.clone();
            if p.property != "rotation_z"
                && let Some(at) = props
                    .iter()
                    .position(|(attr, _)| attr == "animator:rotation")
                && query::owning_layer(tx.stage(), a)
                    .is_some_and(|l| crate::text_outlines::per_character_3d(tx.stage(), &l))
            {
                let turns = TURNS.map(|attr| (attr.to_owned(), Value::Float(0.0)));
                props.splice(at..at, turns);
            }
            for (attr, value) in &props {
                // The animator's Add menu keeps a property it already has.
                if crate::query::attr_spec(tx.stage(), a, attr).is_none() {
                    set(tx, a, attr, value.clone())?;
                }
            }
        }
        Ok(AnimatorsOutput { animators })
    }
}

/// The axes `tags` of the fonts of text `layer`: what is said of each, and where the first font that
/// has it is on it.
fn axes_of(
    stage: &bae_model::Stage,
    layer: &PrimPath,
    tags: &[String],
) -> Result<Vec<(String, Axis, f64)>, CommandError> {
    let doc = crate::text_paste::document_at(stage, layer, Time::ZERO);
    let doc = doc.ok_or_else(|| fail("the layer has no text"))?;
    let fonts = std::iter::once(&doc.style).chain(doc.runs.iter().map(|run| &run.style));
    let mut fonts: Vec<&str> = fonts.map(|style| style.font.as_str()).collect();
    fonts.dedup();
    let axis = |tag: &String| {
        let found = (fonts.iter()).find_map(|font| bae_text::place_on_axis(font, tag));
        let (axis, at) = found.ok_or_else(|| {
            fail(format!(
                "the text's font has no axis `{tag}`, or is not on this computer: install it first, or give \
                 the animator the number yourself: attr.set `{}{tag}` on it (a weight: 1 to 1000)",
                font_axis::PREFIX
            ))
        })?;
        Ok((tag.clone(), axis, at))
    };
    tags.iter().map(axis).collect()
}

/// Whether the text of `layer` has a font with the axis `tag`.
pub fn has_axis(stage: &bae_model::Stage, layer: &PrimPath, tag: &str) -> bool {
    axes_of(stage, layer, &[tag.to_owned()]).is_ok()
}

/// Gives `animator` the axis `tag` where the font is on it, in After Effects' next free place. One
/// it has stays as it is.
fn add_axis(
    tx: &mut Transaction<'_>,
    animator: &PrimPath,
    tag: &str,
    axis: Axis,
    at: f64,
) -> Result<(), CommandError> {
    let attr = format!("{}{tag}", font_axis::PREFIX);
    if crate::query::attr_spec(tx.stage(), animator, &attr).is_some() {
        return Ok(());
    }
    let there = tx.stage().prim(animator);
    let there = there.map(|view| font_axis::all(&view)).unwrap_or_default();
    let taken = |slot: u8| {
        there
            .iter()
            .any(|(_, a)| a.as_ref().is_some_and(|a| a.slot == slot))
    };
    let slot = (1..=u8::MAX).find(|slot| !taken(*slot)).unwrap_or(0);
    // (First what is said of it: the number is kept within that.)
    let of = format!("{}{tag}", font_axis::OF_PREFIX);
    set(tx, animator, &of, Axis { slot, ..axis }.value())?;
    set(tx, animator, &attr, Value::Float(at))
}

// ---------------------------------------------------------------------------

pub struct AddTextSelector;

#[derive(Deserialize, JsonSchema)]
pub struct AddTextSelectorParams {
    /// The animator that gets the selector.
    #[serde(default)]
    pub animator: Option<PrimPath>,
    /// Without `animator`: each of these text layers gets a new one with only this selector.
    #[serde(default)]
    pub layers: Vec<PrimPath>,
    /// `range`, `wiggly` or `expression`.
    #[serde(default = "range")]
    pub selector: String,
}

/// AE's Amount expression of a new Expression Selector.
pub const EXPRESSION_SELECTOR_DEFAULT: &str = "selectorValue * textIndex/textTotal";

/// The selector type of a selector prim (`range` when not set).
pub fn selector_kind(stage: &bae_model::Stage, selector: &PrimPath) -> String {
    stage
        .prim(selector)
        .and_then(|v| query::static_value(&v, "selector_type"))
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| "range".into())
}

fn range() -> String {
    "range".into()
}

impl Command for AddTextSelector {
    type Params = AddTextSelectorParams;
    type Output = PathOutput;
    const ID: &'static str = "text.add_selector";
    const TITLE: &'static str = "Add Text Selector";
    const DESCRIPTION: &'static str = "Add a selector to a text animator, or to text layers in an animator of its own (AE Animation > Add Text Selector, the animator's Add > Selector menu). Returns the (last) selector.";

    fn run(&self, tx: &mut Transaction<'_>, p: Self::Params) -> Result<Self::Output, CommandError> {
        let kind = p.selector.as_str();
        if !matches!(kind, "range" | "wiggly" | "expression") {
            return Err(fail(format!("unknown selector `{kind}`")));
        }
        if let Some(animator) = &p.animator {
            return add_selector(tx, animator, kind);
        }
        let mut added = Err(fail("no animator and no text layer to add a selector to"));
        for layer in &p.layers {
            let animator = new_animator(tx, layer)?;
            // (It comes with a range selector.)
            for path in selectors_of(tx.stage(), &animator) {
                bae_model::commands::DeletePrim
                    .run(tx, bae_model::commands::DeletePrimParams { path })?;
            }
            added = add_selector(tx, &animator, kind);
        }
        added
    }
}

/// A new animator of text `layer`, with a range selector.
fn new_animator(tx: &mut Transaction<'_>, layer: &PrimPath) -> Result<PrimPath, CommandError> {
    crate::util::ensure_unlocked(tx.stage(), [layer])?;
    let n = animators_of(tx.stage(), layer).len() + 1;
    let folder = crate::util::child(layer, ANIMATORS)?;
    let shown = next_name(tx.stage(), layer);
    let name = query::unique_child_name(tx.stage(), &folder, &format!("animator_{n}"));
    let params = CreateTextAnimatorParams {
        layer: layer.clone(),
        name,
    };
    let created = CreateTextAnimator.run(tx, params)?;
    set(tx, &created.path, "name", Value::String(shown))?;
    Ok(created.path)
}

fn add_selector(
    tx: &mut Transaction<'_>,
    animator: &PrimPath,
    kind: &str,
) -> Result<PathOutput, CommandError> {
    crate::util::ensure_unlocked(tx.stage(), [animator])?;
    let n = selectors_of(tx.stage(), animator)
        .iter()
        .filter(|s| selector_kind(tx.stage(), s) == kind)
        .count()
        + 1;
    let name = query::unique_child_name(tx.stage(), animator, &format!("{kind}_{n}"));
    let path = crate::util::child(animator, &name)?;
    CreatePrim.run(
        tx,
        CreatePrimParams {
            path: path.clone(),
            prim_type: PrimType::TEXT_SELECTOR,
            index: None,
        },
    )?;
    if kind != "range" {
        set(tx, &path, "selector_type", Value::Enum(kind.into()))?;
    }
    // AE: Wiggly Selectors start in Intersect mode; the Expression
    // Selector has no Mode, and its Amount has AE's default expression.
    if kind == "wiggly" {
        set(tx, &path, "mode", Value::Enum("intersect".into()))?;
    }
    if kind == "expression" {
        bae_model::commands::SetExpression.run(
            tx,
            bae_model::commands::SetExpressionParams {
                path: path.clone(),
                attr: "expression_amount".into(),
                source: Some(EXPRESSION_SELECTOR_DEFAULT.into()),
                enabled: true,
            },
        )?;
    }
    Ok(PathOutput { path })
}

// ---------------------------------------------------------------------------

pub struct RemoveTextAnimators;

#[derive(Deserialize, JsonSchema)]
pub struct RemoveTextAnimatorsParams {
    pub layers: Vec<PrimPath>,
}

impl Command for RemoveTextAnimators {
    type Params = RemoveTextAnimatorsParams;
    type Output = ();
    const ID: &'static str = "text.remove_animators";
    const TITLE: &'static str = "Remove All Text Animators";
    const DESCRIPTION: &'static str =
        "Remove every animator of text layers (AE Animation > Remove All Text Animators).";

    fn run(&self, tx: &mut Transaction<'_>, p: Self::Params) -> Result<(), CommandError> {
        crate::util::ensure_unlocked(tx.stage(), p.layers.iter())?;
        let all: Vec<PrimPath> = p
            .layers
            .iter()
            .flat_map(|l| animators_of(tx.stage(), l))
            .collect();
        let comps = crate::essential::comps_around(tx.stage(), &all);
        crate::layer::delete_prims(tx, &all, bae_model::Time::ZERO)?;
        crate::essential::forget_deleted(tx, &comps)
    }
}
