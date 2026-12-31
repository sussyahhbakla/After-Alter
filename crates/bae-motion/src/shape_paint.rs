//! `shape.set_paint`: the paint menu next to a shape's Fill Color / Stroke
//! Color in AE 26's Properties panel (None, Solid Color, Linear Gradient,
//! Radial Gradient).
//!
//! As AE: None turns the item off (its eye in the Timeline); a solid fill or
//! stroke becomes a Gradient Fill / Gradient Stroke in its place and back,
//! keeping what both kinds have (opacity, width, caps, joins, blending …, with
//! their keyframes; Composite goes back to its default); a gradient switches
//! between linear and radial in place. The Tools panel's Fill Options and
//! Stroke Options also give what it becomes its color or gradient, and set the
//! opacity and the blending mode of all of them.

use bae_model::gradient::GradientColors;
use bae_model::{Command, CommandError, PrimPath, PrimType, Time, Value, schema};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::keys::{SetAt, SetAtParams};
use crate::query;
use crate::util::{child, create, ensure_unlocked, fail, set, write_attr};

/// What paints a shape's fill or stroke.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Paint {
    /// The item turned off.
    None,
    #[default]
    Solid,
    LinearGradient,
    RadialGradient,
}

/// A gradient's colors, as a Gradient Fill has them.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize, JsonSchema)]
pub struct Gradient {
    /// `[location, r, g, b]` per color stop, then `[location, opacity]` per
    /// opacity stop (all 0-1), then the midpoints if `opacity_stops` is given.
    pub colors: Vec<f64>,
    pub color_stops: usize,
    #[serde(default)]
    pub opacity_stops: usize,
}

impl Default for Gradient {
    /// White to black (AE).
    fn default() -> Self {
        Gradient::from(&GradientColors::default())
    }
}

impl From<&GradientColors> for Gradient {
    fn from(g: &GradientColors) -> Self {
        let (colors, opacity_stops) = if g.has_midpoints() {
            g.to_list()
        } else {
            (g.flat(), 0)
        };
        Gradient {
            colors,
            color_stops: g.colors.len(),
            opacity_stops,
        }
    }
}

impl Gradient {
    pub fn parse(&self) -> GradientColors {
        GradientColors::parse(&self.colors, self.color_stops, self.opacity_stops)
    }

    fn write(
        &self,
        tx: &mut bae_model::Transaction<'_>,
        item: &PrimPath,
    ) -> Result<(), CommandError> {
        let stops = Value::Int(self.color_stops as i64);
        set(tx, item, "colors", Value::FloatList(self.colors.clone()))?;
        set(tx, item, "color_stops", stops)?;
        if self.opacity_stops > 0 {
            let stops = Value::Int(self.opacity_stops as i64);
            set(tx, item, "opacity_stops", stops)?;
        }
        Ok(())
    }
}

/// A new shape's fill or stroke, as the Tools panel has it.
pub(crate) struct NewPaint<'a> {
    pub stroke: bool,
    /// Numbered base name; `None`: the type's.
    pub name: Option<&'a str>,
    pub paint: Paint,
    pub color: [f64; 4],
    pub gradient: Option<&'a Gradient>,
    pub opacity: Option<f64>,
    pub blend_mode: Option<&'a str>,
}

impl NewPaint<'_> {
    /// Puts it last into `folder`. None is a solid one that is off (AE 26.2.1).
    pub(crate) fn create(
        &self,
        tx: &mut bae_model::Transaction<'_>,
        folder: &PrimPath,
    ) -> Result<PrimPath, CommandError> {
        let solid = matches!(self.paint, Paint::None | Paint::Solid);
        let ty = paint_type(self.stroke, if solid { Paint::Solid } else { self.paint });
        let base = self.name.unwrap_or(crate::names::localized(base_name(&ty)));
        let name = format!("{base} 1");
        let item = child(folder, &query::sanitize_name(&name))?;
        create(tx, &item, ty, None)?;
        set(tx, &item, "name", Value::String(name))?;
        if solid {
            set(tx, &item, "color", Value::Color(self.color))?;
        } else {
            set(tx, &item, "gradient_type", gradient_type(self.paint))?;
            self.gradient
                .unwrap_or(&Gradient::default())
                .write(tx, &item)?;
        }
        if self.paint == Paint::None {
            set(tx, &item, "enabled", Value::Bool(false))?;
        }
        if let Some(o) = self.opacity {
            set(tx, &item, "opacity", Value::Float(o))?;
        }
        if let Some(mode) = self.blend_mode.filter(|m| *m != "normal") {
            set(tx, &item, "blend_mode", Value::Enum(mode.into()))?;
        }
        Ok(item)
    }
}

fn gradient_type(paint: Paint) -> Value {
    let radial = paint == Paint::RadialGradient;
    Value::Enum(if radial { "radial" } else { "linear" }.into())
}

fn base_name(ty: &PrimType) -> &'static str {
    if *ty == PrimType::FILL {
        "Fill"
    } else if *ty == PrimType::STROKE {
        "Stroke"
    } else if *ty == PrimType::GRADIENT_FILL {
        "Gradient Fill"
    } else {
        "Gradient Stroke"
    }
}

pub struct SetShapePaint;

#[derive(Deserialize, JsonSchema)]
pub struct SetShapePaintParams {
    /// Fill, Stroke, Gradient Fill or Gradient Stroke items.
    pub items: Vec<PrimPath>,
    /// What they become; omitted: each stays what it is.
    #[serde(default)]
    pub paint: Option<Paint>,
    /// With `paint` solid: their color (straight RGBA 0-1). Omitted, an item
    /// that was a gradient becomes white.
    #[serde(default)]
    pub color: Option<[f64; 4]>,
    /// The colors of an item that becomes a gradient (default: white to
    /// black); one that is a gradient keeps its own.
    #[serde(default)]
    pub gradient: Option<Gradient>,
    /// Percent, for all of them: a keyframe at `time` where it is animated.
    #[serde(default)]
    pub opacity: Option<f64>,
    /// `normal`, `multiply` ..., for all of them.
    #[serde(default)]
    pub blend_mode: Option<String>,
    /// Comp time (flicks) of `opacity`.
    #[serde(default)]
    pub time: Time,
}

/// The items afterwards, in the order given (a replaced item has a new path).
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SetShapePaintOutput {
    pub items: Vec<PrimPath>,
}

/// The item type that paints `paint`, for a stroke or a fill.
fn paint_type(stroke: bool, paint: Paint) -> PrimType {
    match (stroke, paint) {
        (false, Paint::Solid) => PrimType::FILL,
        (true, Paint::Solid) => PrimType::STROKE,
        (false, _) => PrimType::GRADIENT_FILL,
        (true, _) => PrimType::GRADIENT_STROKE,
    }
}

/// The current paint of a fill or stroke item.
pub fn paint_of(stage: &bae_model::Stage, item: &PrimPath) -> Option<Paint> {
    let view = stage.prim(item)?;
    let ty = view.prim_type()?.clone();
    if query::static_value(&view, "enabled").and_then(|v| v.as_bool()) == Some(false) {
        return Some(Paint::None);
    }
    if ty == PrimType::FILL || ty == PrimType::STROKE {
        return Some(Paint::Solid);
    }
    if ty == PrimType::GRADIENT_FILL || ty == PrimType::GRADIENT_STROKE {
        let radial = query::static_value(&view, "gradient_type")
            .and_then(|v| v.as_str().map(|s| s == "radial"))
            .unwrap_or(false);
        return Some(if radial {
            Paint::RadialGradient
        } else {
            Paint::LinearGradient
        });
    }
    None
}

impl Command for SetShapePaint {
    type Params = SetShapePaintParams;
    type Output = SetShapePaintOutput;
    const ID: &'static str = "shape.set_paint";
    const TITLE: &'static str = "Change Color Type";
    const DESCRIPTION: &'static str = "Make shape fills or strokes None (off), a solid color, or a linear or radial gradient (AE Properties panel's color menu).";

    fn run(
        &self,
        tx: &mut bae_model::Transaction<'_>,
        p: Self::Params,
    ) -> Result<SetShapePaintOutput, CommandError> {
        let mut items = Vec::new();
        for item in p.items {
            let ty = tx
                .stage()
                .prim(&item)
                .and_then(|v| v.prim_type().cloned())
                .ok_or_else(|| fail(format!("{item} does not exist")))?;
            let stroke = ty == PrimType::STROKE || ty == PrimType::GRADIENT_STROKE;
            if !(stroke || ty == PrimType::FILL || ty == PrimType::GRADIENT_FILL) {
                return Err(fail(format!("{item} is not a fill or stroke")));
            }
            let layer = query::owning_layer(tx.stage(), &item)
                .ok_or_else(|| fail(format!("{item} is not in a shape layer")))?;
            ensure_unlocked(tx.stage(), [&layer])?;
            let target = match p.paint {
                Some(Paint::None) => {
                    set(tx, &item, "enabled", Value::Bool(false))?;
                    items.push(item);
                    continue;
                }
                Some(paint) => paint_type(stroke, paint),
                None => ty.clone(),
            };
            let becomes = target != ty;
            let item = if becomes {
                replace(tx, &item, &ty, &target)?
            } else {
                item
            };
            if let Some(paint) = p.paint {
                set(tx, &item, "enabled", Value::Bool(true))?;
                if paint != Paint::Solid {
                    set(tx, &item, "gradient_type", gradient_type(paint))?;
                    if let Some(gradient) = p.gradient.as_ref().filter(|_| becomes) {
                        gradient.write(tx, &item)?;
                    }
                } else if let Some(color) = p.color {
                    let time = query::to_key_time(tx.stage(), &item, p.time);
                    set_at(tx, &item, "color", time, Value::Color(color))?;
                }
            }
            if let Some(opacity) = p.opacity {
                let time = query::to_key_time(tx.stage(), &item, p.time);
                set_at(tx, &item, "opacity", time, Value::Float(opacity))?;
            }
            if let Some(mode) = &p.blend_mode {
                set(tx, &item, "blend_mode", Value::Enum(mode.clone()))?;
            }
            items.push(item);
        }
        Ok(SetShapePaintOutput { items })
    }
}

/// A value at `time`, as an edit in a panel sets it.
fn set_at(
    tx: &mut bae_model::Transaction<'_>,
    item: &PrimPath,
    attr: &str,
    time: Time,
    value: Value,
) -> Result<(), CommandError> {
    let edit = SetAtParams {
        auto_key: false,
        path: item.clone(),
        attr: attr.into(),
        time,
        value,
        exact: false,
    };
    SetAt.run(tx, edit)
}

/// Put an item of type `to` where `item` (of type `from`) is, with the
/// attributes both types have; returns its path.
fn replace(
    tx: &mut bae_model::Transaction<'_>,
    item: &PrimPath,
    from: &PrimType,
    to: &PrimType,
) -> Result<PrimPath, CommandError> {
    let folder = item
        .parent()
        .ok_or_else(|| fail(format!("{item} has no parent")))?;
    let index = tx.stage().children(&folder).iter().position(|c| c == item);
    let kept: Vec<_> = schema::attr_defs(to)
        .iter()
        .filter(|d| !matches!(d.name, "gradient_type" | "composite"))
        .filter(|d| schema::attr_def(from, d.name).is_some())
        .filter_map(|d| query::attr_spec(tx.stage(), item, d.name).map(|s| (d.name, s.clone())))
        .collect();
    crate::layer::delete_prims(tx, std::slice::from_ref(item), Time::ZERO)?;
    let name = crate::names::next_numbered(tx, &folder, crate::names::localized(base_name(to)));
    let path = child(
        &folder,
        &query::unique_child_name(tx.stage(), &folder, &name),
    )?;
    create(tx, &path, to.clone(), index)?;
    set(tx, &path, "name", Value::String(name))?;
    for (attr, spec) in kept {
        write_attr(tx, &path, attr, spec)?;
    }
    Ok(path)
}
