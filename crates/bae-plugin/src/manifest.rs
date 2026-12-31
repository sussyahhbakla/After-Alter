//! `bae-plugin.toml` (spec §5): types, parsing and validation.
//!
//! Parsing ([`PluginManifest::parse`]) checks TOML syntax, value types and
//! unknown keys (with line and column). [`PluginManifest::validate`] then checks
//! the rules that serde cannot express: id syntax, uniqueness, ranges, form
//! specific keys, pass/texture consistency and expression syntax. Shader
//! compilation is a separate step ([`crate::wgsl`]).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use bae_plugin_sdk::ApiVersion;
use serde::{Deserialize, Deserializer};

use crate::diag::Diagnostic;
use crate::expr::Expr;
use crate::id;

/// File name of the manifest at the package root.
pub const MANIFEST_FILE: &str = "bae-plugin.toml";

/// The manifest format version this host reads.
pub const SCHEMA_VERSION: u32 = 1;

/// A parsed `bae-plugin.toml`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginManifest {
    /// Manifest format version (must be [`SCHEMA_VERSION`]).
    pub schema_version: u32,
    /// `[plugin]`.
    pub plugin: PluginInfo,
    /// `[native]`: native libraries (required iff a contribution is native).
    #[serde(default)]
    pub native: Option<NativeSection>,
    /// `[script]`: the JS entry module (required iff a contribution is a script).
    #[serde(default)]
    pub script: Option<ScriptSection>,
    /// `[permissions]`.
    #[serde(default)]
    pub permissions: Permissions,
    /// `[dependencies]`: plugin id → requirement.
    #[serde(default)]
    pub dependencies: BTreeMap<String, DependencySpec>,
    /// `[exports]`.
    #[serde(default)]
    pub exports: Exports,
    /// `[[effect]]`.
    #[serde(default, rename = "effect")]
    pub effects: Vec<EffectDecl>,
    /// `[[command]]`.
    #[serde(default, rename = "command")]
    pub commands: Vec<CommandDecl>,
    /// `[[automation]]` (automation scripts, AE File > Scripts).
    #[serde(default, rename = "automation")]
    pub automations: Vec<AutomationDecl>,
    /// `[[shape_operator]]` (parsed; loaded in a later API version).
    #[serde(default, rename = "shape_operator")]
    pub shape_operators: Vec<OtherDecl>,
    /// `[[text_selector]]` (reserved).
    #[serde(default, rename = "text_selector")]
    pub text_selectors: Vec<OtherDecl>,
    /// `[[importer]]`.
    #[serde(default, rename = "importer")]
    pub importers: Vec<OtherDecl>,
    /// `[[exporter]]`.
    #[serde(default, rename = "exporter")]
    pub exporters: Vec<OtherDecl>,
    /// `[[codec]]`.
    #[serde(default, rename = "codec")]
    pub codecs: Vec<OtherDecl>,
    /// `[[panel]]`.
    #[serde(default, rename = "panel")]
    pub panels: Vec<PanelDecl>,
    /// `[[workspace]]`.
    #[serde(default, rename = "workspace")]
    pub workspaces: Vec<OtherDecl>,
    /// `[[keymap]]`.
    #[serde(default, rename = "keymap")]
    pub keymaps: Vec<OtherDecl>,
    /// `[[expression_library]]`.
    #[serde(default, rename = "expression_library")]
    pub expression_libraries: Vec<OtherDecl>,
    /// `[[preset]]`: animation presets, listed with the user's own.
    #[serde(default, rename = "preset")]
    pub presets: Vec<FileDecl>,
    /// `[[template]]`: projects to begin a new one from.
    #[serde(default, rename = "template")]
    pub templates: Vec<FileDecl>,
    /// `[market]`: what the plug-in market shows beside `[plugin]`.
    #[serde(default)]
    pub market: Option<MarketInfo>,
    /// `[x]`: vendor extensions, ignored by the host.
    #[serde(default)]
    pub x: Option<toml::Table>,
}

/// `[plugin]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PluginInfo {
    /// Reverse-DNS plugin id (spec §5.2).
    pub id: String,
    /// Plugin version (semver 2.0).
    #[serde(deserialize_with = "de_version")]
    pub version: semver::Version,
    /// Minimum BAE plugin API (`"MAJOR.MINOR"`), spec §6.6.
    #[serde(deserialize_with = "de_api")]
    pub api: ApiVersion,
    /// Default (English) display name.
    pub name: String,
    /// One-line description.
    #[serde(default)]
    pub description: String,
    /// Authors.
    #[serde(default)]
    pub authors: Vec<String>,
    /// SPDX expression (informational).
    #[serde(default)]
    pub license: Option<String>,
    /// Home page.
    #[serde(default)]
    pub homepage: Option<String>,
    /// Requirement on the BAE application version.
    #[serde(default, deserialize_with = "de_opt_req")]
    pub host: Option<semver::VersionReq>,
    /// Platform restriction (empty = everything the forms allow).
    #[serde(default)]
    pub platforms: Vec<String>,
    /// Plugin ids this plugin supersedes.
    #[serde(default)]
    pub replaces: Vec<String>,
    /// Icon (SVG, package-relative).
    #[serde(default)]
    pub icon: Option<String>,
}

/// The plug-in API of manifests. (That of programs is [`ApiVersion::CURRENT`]: what came with 1.1
/// is for things that are none.)
pub const API: bae_plugin_sdk::HostApiSupport = bae_plugin_sdk::HostApiSupport {
    current: ApiVersion::new(1, 1),
    compatible_0x_minors: &[1],
};

/// The last BAE that does not know API 1.1: one that uses it has to say that it is not for that.
const LAST_WITHOUT_1_1: semver::Version = semver::Version::new(0, 2, 13);

/// Whether the manifest may have what came with API 1.1.
fn is_1_1(api: ApiVersion) -> bool {
    api.major == 1 && api.minor >= 1
}

/// The category of the Effect menu whose effects the market has as a kind of their own.
const TRANSITION: &str = "Transition";

/// The id of a category of the Effect menu: `Blur & Sharpen` is `blur-sharpen`.
fn category_id(category: &str) -> Option<String> {
    let known = crate::advice::EFFECT_CATEGORIES.contains(&category);
    let words = category.split([' ', '&']).filter(|word| !word.is_empty());
    known.then(|| words.collect::<Vec<_>>().join("-").to_lowercase())
}

/// The categories of the plug-in market, for API 1.0. (Later ones have those of
/// `market/kinds.json`, and a category more is no matter of the program.)
pub const MARKET_CATEGORIES: &[&str] = &[
    "stylize",
    "blur-sharpen",
    "color",
    "distort",
    "generate",
    "transition",
    "text",
    "motion",
    "template",
    "workflow",
    "other",
];

/// `[market]` (docs/spec/plugin-market.md). English; the other languages are in the locales.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarketInfo {
    /// What it mainly is, of what is in it (API 1.1): `font`.
    #[serde(default)]
    pub kind: Option<String>,
    /// One of [`MARKET_CATEGORIES`]; with API 1.1 one of its main kind.
    pub category: String,
    /// More words it is found by.
    #[serde(default)]
    pub tags: Vec<String>,
    /// The picture in the list (package-relative PNG, JPEG or WebP).
    #[serde(default)]
    pub cover: Option<String>,
    /// More pictures.
    #[serde(default)]
    pub screenshots: Vec<String>,
    /// What it does, in some sentences.
    #[serde(default)]
    pub about: String,
    /// What is new in this version.
    #[serde(default)]
    pub changes: String,
    /// Where its source is.
    #[serde(default)]
    pub repository: Option<String>,
}

/// `[native]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeSection {
    /// Entry symbol; only `bae_plugin_entry` is allowed in API 0.x/1.x.
    #[serde(default)]
    pub entry: Option<String>,
    /// Isolation mode.
    #[serde(default)]
    pub isolation: Isolation,
    /// Platform key → package-relative library path.
    #[serde(default)]
    pub libraries: BTreeMap<String, String>,
}

/// Where a native plugin runs (spec §15).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Isolation {
    /// In the host process (default, fastest).
    #[default]
    InProcess,
    /// In `bae-plugin-runner`, frames through shared memory.
    OutOfProcess,
    /// Out of process unless the user switched it to in-process.
    PreferOutOfProcess,
}

/// `[script]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScriptSection {
    /// ES module entry (package-relative).
    pub entry: String,
    /// Heap limit in MiB (default 64, max 1024).
    #[serde(default)]
    pub memory_limit_mb: Option<u32>,
}

/// `[permissions]` (spec §5.3.4, §21).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Permissions {
    /// Project access; `None` = the default of the form (scripts: read).
    #[serde(default)]
    pub project: Option<ProjectAccess>,
    /// Filesystem scopes such as `read:project`.
    #[serde(default)]
    pub filesystem: Vec<String>,
    /// Network origins.
    #[serde(default)]
    pub network: Vec<String>,
    /// Clipboard access: `none`, `read`, `write`, `read-write`.
    #[serde(default)]
    pub clipboard: Option<String>,
    /// May spawn child processes.
    #[serde(default)]
    pub process: bool,
    /// May use `bae.gpu.native`.
    #[serde(default)]
    pub gpu_native: bool,
    /// May request rendered frames.
    #[serde(default)]
    pub render: bool,
}

pub use bae_script::ProjectAccess;

/// One `[dependencies]` entry.
#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
pub enum DependencySpec {
    /// `"^1.2"`.
    Req(#[serde(deserialize_with = "de_req")] semver::VersionReq),
    /// `{ version = "^1.2", optional = true }`.
    Detailed {
        /// Requirement.
        #[serde(deserialize_with = "de_req")]
        version: semver::VersionReq,
        /// The plugin works without it.
        #[serde(default)]
        optional: bool,
    },
}

/// `[exports]`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exports {
    /// WGSL files dependents may include.
    #[serde(default)]
    pub wgsl: Vec<String>,
    /// JS modules dependents may import.
    #[serde(default)]
    pub js: Vec<String>,
}

/// Effect class (spec §3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EffectClass {
    /// Processes its layer (most effects).
    #[default]
    Filter,
    /// Creates pixels; the input is optional.
    Generator,
    /// Blends from the layer (`input`) to `to` by a progress parameter.
    Transition,
}

/// How an effect is implemented.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EffectImplementation {
    /// Declarative WGSL package (spec §11).
    Wgsl,
    /// Native code behind the C ABI.
    Native,
}

/// Effect capability flags (manifest spelling of `BAE_EFFECT_FLAG_*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EffectFlag {
    /// Output pixel depends only on the same input pixel.
    PixelIndependent,
    /// The alpha stays as it is, whatever the parameters.
    KeepsAlpha,
    /// An alpha of 1 stays 1, whatever the parameters. Others may change.
    KeepsOpaque,
    /// Result may exceed the input extent.
    ExpandsBuffer,
    /// Result may be smaller than the input.
    ShrinksBuffer,
    /// Output changes over time at constant parameters.
    NonParamVary,
    /// Reads inputs or parameters at other times.
    WideTimeInput,
    /// Reads the shutter angle / phase.
    UsesShutter,
    /// Depends on the comp camera.
    UsesCamera,
    /// Depends on the comp lights.
    UsesLights,
    /// Never cache.
    NonDeterministic,
    /// (Native CPU) output may alias input.
    InPlace,
}

/// Native threading declaration (informational in the manifest).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Threading {
    /// The host serializes every render call into the effect.
    SerialGlobal,
    /// Concurrent across render instances only.
    SerialInstance,
    /// No restriction (AE multi-frame rendering safe).
    Concurrent,
}

/// Native render device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Device {
    /// `render_cpu`.
    Cpu,
    /// `render_gpu`.
    Gpu,
}

/// Declarative shader style (spec §11.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShaderStyle {
    /// One pixel function; the host generates the kernel and may fuse chains.
    Pixel,
    /// Author-written `@compute` passes.
    Compute,
}

/// `[[effect]]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectDecl {
    /// Contribution id.
    pub id: String,
    /// Default display name.
    pub name: String,
    /// Effects & Presets category (well-known English key).
    #[serde(default)]
    pub category: String,
    /// Description (tooltip, MCP).
    #[serde(default)]
    pub description: String,
    /// Class.
    #[serde(default)]
    pub class: EffectClass,
    /// Implementation form.
    pub implementation: EffectImplementation,
    /// Search keywords.
    #[serde(default)]
    pub keywords: Vec<String>,
    /// AE matchNames this effect can stand in for on AE import.
    #[serde(default)]
    pub ae_match_names: Vec<String>,
    /// Capability flags.
    #[serde(default)]
    pub flags: Vec<EffectFlag>,
    /// Native: threading (informational listing value).
    #[serde(default)]
    pub threading: Option<Threading>,
    /// Native: devices.
    #[serde(default)]
    pub devices: Vec<Device>,
    /// Declarative: the WGSL file.
    #[serde(default)]
    pub shader: Option<String>,
    /// Declarative: WGSL files concatenated before `shader`.
    #[serde(default)]
    pub includes: Vec<String>,
    /// Declarative: WGSL features (`f16`).
    #[serde(default)]
    pub features: Vec<String>,
    /// Declarative: style; default compute iff `[[effect.pass]]` exists.
    #[serde(default)]
    pub style: Option<ShaderStyle>,
    /// Declarative pixel style: the pixel function (default: id with `-` → `_`).
    #[serde(default)]
    pub entry: Option<String>,
    /// Declarative: skip the effect when this expression is true.
    #[serde(default)]
    pub identity_when: Option<String>,
    /// Declarative: about how many nanoseconds a pixel takes an Apple M4's GPU
    /// in each pass, for effects that can take long: the host then draws the
    /// picture in bands, each a submission of its own.
    #[serde(default)]
    pub cost: Option<String>,
    /// Declarative: ROI rules.
    #[serde(default)]
    pub roi: Option<RoiDecl>,
    /// Parameters.
    #[serde(default, rename = "param")]
    pub params: Vec<ParamDecl>,
    /// Compute style: intermediate textures.
    #[serde(default, rename = "texture")]
    pub textures: Vec<TextureDecl>,
    /// Compute style: passes, in execution order.
    #[serde(default, rename = "pass")]
    pub passes: Vec<PassDecl>,
    /// Data migrations from older plugin versions.
    #[serde(default, rename = "migration")]
    pub migrations: Vec<MigrationDecl>,
}

impl EffectDecl {
    /// The effective shader style.
    pub fn shader_style(&self) -> ShaderStyle {
        self.style.unwrap_or(if self.passes.is_empty() {
            ShaderStyle::Pixel
        } else {
            ShaderStyle::Compute
        })
    }

    /// Pixel style: the pixel function name.
    pub fn pixel_entry(&self) -> String {
        self.entry
            .clone()
            .unwrap_or_else(|| self.id.replace('-', "_"))
    }

    /// `true` if the flag is declared.
    pub fn has_flag(&self, flag: EffectFlag) -> bool {
        self.flags.contains(&flag)
    }

    /// A parameter by key.
    pub fn param(&self, key: &str) -> Option<&ParamDecl> {
        self.params.iter().find(|p| p.key == key)
    }
}

/// `[effect.roi]` (spec §11.6).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoiDecl {
    /// Read the complete upstream image (e.g. a spherical reprojection).
    #[serde(default)]
    pub whole_input: bool,
    /// Output width and height expressions in full-resolution pixels.
    #[serde(default)]
    pub size: Option<[String; 2]>,
    /// Extent of the result.
    #[serde(default)]
    pub extent: Option<RoiExtent>,
    /// Read margin on all sides (expression, full-resolution layer pixels).
    #[serde(default)]
    pub read: Option<String>,
    /// Left margin (overrides `read`).
    #[serde(default)]
    pub read_left: Option<String>,
    /// Right margin.
    #[serde(default)]
    pub read_right: Option<String>,
    /// Top margin.
    #[serde(default)]
    pub read_top: Option<String>,
    /// Bottom margin.
    #[serde(default)]
    pub read_bottom: Option<String>,
    /// The result grows by the mirrored read margins.
    #[serde(default)]
    pub grows: bool,
}

impl RoiDecl {
    /// Margin expressions `[left, top, right, bottom]` (falling back to `read`).
    pub fn margin_sources(&self) -> [Option<&str>; 4] {
        fn side<'a>(s: &'a Option<String>, read: Option<&'a str>) -> Option<&'a str> {
            s.as_deref().or(read)
        }
        let read = self.read.as_deref();
        [
            side(&self.read_left, read),
            side(&self.read_top, read),
            side(&self.read_right, read),
            side(&self.read_bottom, read),
        ]
    }
}

/// Result extent of a declarative effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RoiExtent {
    /// The input's result rect (default for filters and transitions).
    Input,
    /// The layer bounds (default for generators).
    Layer,
    /// Whatever is requested.
    Infinite,
}

/// Parameter types (spec §5.3.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ParamType {
    /// Float slider → `f32`.
    Float,
    /// Integer slider → `i32`.
    Int,
    /// Angle in degrees → `f32`.
    Angle,
    /// Checkbox → `u32` 0/1.
    Checkbox,
    /// Straight RGBA color → `vec4<f32>`.
    Color,
    /// 2D point (layer pixels) → `vec2<f32>` render pixels.
    Point,
    /// 3D point → `vec3<f32>`.
    #[serde(rename = "point3d")]
    Point3d,
    /// Popup; the value is the 1-based choice index (AE) → `u32`.
    Popup,
    /// A layer of the comp → texture `bae_tex_<key>`.
    Layer,
    /// Starts a twirly group; members name it in `group`.
    Group,
    /// A button.
    Button,
    /// Text (reserved: not in the API 0.1 document model).
    String,
    /// An asset reference (reserved).
    Asset,
    /// Opaque bytes for native effects or UI-only metadata in WGSL effects.
    Arbitrary,
    /// A mask reference (native only).
    Path,
}

impl ParamType {
    /// Manifest spelling.
    pub fn name(self) -> &'static str {
        match self {
            ParamType::Float => "float",
            ParamType::Int => "int",
            ParamType::Angle => "angle",
            ParamType::Checkbox => "checkbox",
            ParamType::Color => "color",
            ParamType::Point => "point",
            ParamType::Point3d => "point3d",
            ParamType::Popup => "popup",
            ParamType::Layer => "layer",
            ParamType::Group => "group",
            ParamType::Button => "button",
            ParamType::String => "string",
            ParamType::Asset => "asset",
            ParamType::Arbitrary => "arbitrary",
            ParamType::Path => "path",
        }
    }

    /// The WGSL type of the `BaeParams` field, `None` if the param has no field.
    pub fn wgsl_type(self) -> Option<&'static str> {
        Some(match self {
            ParamType::Float | ParamType::Angle => "f32",
            ParamType::Int => "i32",
            ParamType::Checkbox | ParamType::Popup => "u32",
            ParamType::Color => "vec4<f32>",
            ParamType::Point => "vec2<f32>",
            ParamType::Point3d => "vec3<f32>",
            _ => return None,
        })
    }

    /// `true` if expressions may read the value (`params.<key>`).
    pub fn is_scalar(self) -> bool {
        matches!(
            self,
            ParamType::Float
                | ParamType::Int
                | ParamType::Angle
                | ParamType::Checkbox
                | ParamType::Popup
        )
    }
}

impl fmt::Display for ParamType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Parameter flags (spec §5.3.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ParamFlag {
    /// Not shown.
    Hidden,
    /// Shown greyed out.
    Disabled,
    /// The plugin is told when the value changes (native).
    Supervise,
    /// No stopwatch.
    NotAnimatable,
    /// The value never varies over time (AE `CANNOT_TIME_VARY`).
    CannotTimeVary,
    /// Group starts collapsed.
    StartCollapsed,
    /// Does not affect pixels (excluded from cache keys).
    UiOnly,
    /// No expressions on this parameter.
    NoExpressions,
    /// The transition progress parameter (0..1).
    TransitionProgress,
}

/// Display unit of a numeric parameter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NumberDisplay {
    /// Plain number.
    Number,
    /// Percent.
    Percent,
    /// Pixels.
    Pixels,
    /// Degrees.
    Degrees,
    /// Seconds.
    Seconds,
    /// Frames.
    Frames,
}

impl NumberDisplay {
    /// The `bae_model::ParamKind::Slider::display` token.
    pub fn model_token(self) -> &'static str {
        match self {
            NumberDisplay::Number => "none",
            NumberDisplay::Percent => "percent",
            NumberDisplay::Pixels => "pixels",
            NumberDisplay::Degrees => "degrees",
            NumberDisplay::Seconds => "seconds",
            NumberDisplay::Frames => "frames",
        }
    }
}

/// `[[effect.param]]`. Keys that do not apply to `type` are rejected by
/// [`PluginManifest::validate`].
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParamDecl {
    /// Stable numeric id (AE parameter index / disk id), never reused.
    pub id: u32,
    /// Stable key: WGSL field, expression and script name.
    pub key: String,
    /// Type.
    #[serde(rename = "type")]
    pub ty: ParamType,
    /// Default display name.
    pub name: String,
    /// Key of the `group` param this param belongs to.
    #[serde(default)]
    pub group: Option<String>,
    /// Flags.
    #[serde(default)]
    pub flags: Vec<ParamFlag>,
    /// Shorthand for the `hidden` flag.
    #[serde(default)]
    pub hidden: bool,
    /// Shorthand for the `disabled` flag.
    #[serde(default)]
    pub disabled: bool,
    /// Default value (type-specific).
    #[serde(default)]
    pub default: Option<toml::Value>,
    /// Valid range `[min, max]` (float, int).
    #[serde(default)]
    pub range: Option<[f64; 2]>,
    /// Visible slider range (float, int).
    #[serde(default)]
    pub slider: Option<[f64; 2]>,
    /// Decimal places shown (float).
    #[serde(default)]
    pub precision: Option<u8>,
    /// Display unit (float, int).
    #[serde(default)]
    pub display: Option<NumberDisplay>,
    /// Checkbox / button label.
    #[serde(default)]
    pub label: Option<String>,
    /// Color: the alpha channel is editable.
    #[serde(default)]
    pub alpha: Option<bool>,
    /// Point: `default` is a fraction of the layer size (default true).
    #[serde(default)]
    pub relative: Option<bool>,
    /// Popup: choice labels; the value is the 1-based index. Only append.
    #[serde(default)]
    pub choices: Option<Vec<String>>,
    /// Group: start collapsed.
    #[serde(default)]
    pub collapsed: Option<bool>,
    /// Group: the id of the group's end marker (AE counts it as a parameter).
    #[serde(default)]
    pub end_id: Option<u32>,
    /// String: maximum length.
    #[serde(default)]
    pub max_length: Option<u32>,
    /// String: multi-line editor.
    #[serde(default)]
    pub multiline: Option<bool>,
    /// Asset: accepted extensions.
    #[serde(default)]
    pub extensions: Option<Vec<String>>,
}

impl ParamDecl {
    /// `true` if the flag is set (including the `hidden`/`disabled` shorthands).
    pub fn has_flag(&self, flag: ParamFlag) -> bool {
        self.flags.contains(&flag)
            || (flag == ParamFlag::Hidden && self.hidden)
            || (flag == ParamFlag::Disabled && self.disabled)
    }

    /// Valid range of a numeric param.
    pub fn valid_range(&self) -> [f64; 2] {
        self.range.unwrap_or([-1_000_000.0, 1_000_000.0])
    }

    /// `true` for points whose default is a fraction of the layer size.
    pub fn is_relative_point(&self) -> bool {
        matches!(self.ty, ParamType::Point | ParamType::Point3d) && self.relative.unwrap_or(true)
    }

    /// Default as numbers (`[x]` for scalars), already validated.
    pub fn default_numbers(&self) -> Vec<f64> {
        let n = match self.ty {
            ParamType::Color => 4,
            ParamType::Point => 2,
            ParamType::Point3d => 3,
            _ => 1,
        };
        let mut out = match &self.default {
            None => Vec::new(),
            Some(v) => numbers(v).unwrap_or_default(),
        };
        match self.ty {
            ParamType::Float | ParamType::Int | ParamType::Angle => {
                if out.is_empty() {
                    let [lo, hi] = self.valid_range();
                    out.push(0f64.clamp(lo, hi));
                }
            }
            ParamType::Checkbox => {
                let b = matches!(self.default, Some(toml::Value::Boolean(true)));
                out = vec![f64::from(u8::from(b))];
            }
            ParamType::Popup => {
                if out.is_empty() {
                    out.push(1.0);
                }
            }
            ParamType::Color => {
                if out.is_empty() {
                    out = vec![1.0, 1.0, 1.0, 1.0];
                } else if out.len() == 3 {
                    out.push(1.0);
                }
            }
            ParamType::Point | ParamType::Point3d if out.is_empty() => {
                let fill = if self.is_relative_point() { 0.5 } else { 0.0 };
                out = vec![fill; n];
            }
            _ => {}
        }
        out
    }
}

/// Numbers of a TOML scalar or array (integers become floats).
pub(crate) fn numbers(v: &toml::Value) -> Option<Vec<f64>> {
    let one = |v: &toml::Value| match v {
        toml::Value::Integer(i) => Some(*i as f64),
        toml::Value::Float(f) => Some(*f),
        _ => None,
    };
    match v {
        toml::Value::Array(items) => items.iter().map(one).collect(),
        other => one(other).map(|x| vec![x]),
    }
}

/// `[[effect.texture]]` (spec §11.5).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextureDecl {
    /// Name; bound as `bae_tex_<name>`, written by `bae_store` in its pass.
    pub name: String,
    /// Format.
    #[serde(default)]
    pub format: TextureFormat,
    /// Which rect it covers.
    #[serde(default)]
    pub rect: TextureRect,
    /// Resolution relative to that rect (reserved: must be 1.0 in API 0.1).
    #[serde(default = "one")]
    pub scale: f64,
}

fn one() -> f64 {
    1.0
}

/// Intermediate texture format.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TextureFormat {
    /// The working format (RGBA16F or RGBA32F).
    #[default]
    Working,
    /// RGBA16F.
    Rgba16f,
    /// RGBA32F.
    Rgba32f,
    /// R32F.
    R32f,
    /// RG32F.
    Rg32f,
    /// RGBA8 unorm.
    Rgba8unorm,
}

impl TextureFormat {
    /// WGSL storage texel format, `None` for `working`.
    pub fn wgsl_storage_format(self) -> Option<&'static str> {
        Some(match self {
            TextureFormat::Working => return None,
            TextureFormat::Rgba16f => "rgba16float",
            TextureFormat::Rgba32f => "rgba32float",
            TextureFormat::R32f => "r32float",
            TextureFormat::Rg32f => "rg32float",
            TextureFormat::Rgba8unorm => "rgba8unorm",
        })
    }
}

/// The rect an intermediate texture covers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TextureRect {
    /// The effect's output rect.
    #[default]
    Output,
    /// The (inflated) input rect.
    Input,
}

fn yes() -> bool {
    true
}

/// `[[effect.pass]]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassDecl {
    /// `@compute` entry point.
    pub entry: String,
    /// Sources it reads: `input`, `to`, layer-param keys, texture names.
    #[serde(default)]
    pub reads: Vec<String>,
    /// `output` or a texture name.
    pub writes: String,
    /// The pass runs only while this expression is true: for passes that draw
    /// the same output in different ways, and those that prepare their textures.
    #[serde(default)]
    pub when: Option<String>,
    /// `var<workgroup>` is zero when a workgroup starts, as WGSL has it. A
    /// pass that writes it all before reading it can do without: Windows'
    /// shader compiler takes a minute to clear some thousand words.
    #[serde(default = "yes")]
    pub zero_workgroup_memory: bool,
    /// The host may run it as a fragment shader, where that is faster and it
    /// writes each invocation's own pixel. The last bits can differ.
    #[serde(default = "yes")]
    pub drawable: bool,
}

/// `[[effect.migration]]` (spec §6.5).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MigrationDecl {
    /// Requirement on the plugin version that wrote the data.
    #[serde(deserialize_with = "de_req")]
    pub from: semver::VersionReq,
    /// Old key → new key.
    #[serde(default)]
    pub rename: BTreeMap<String, String>,
    /// Keys whose values are dropped.
    #[serde(default)]
    pub drop: Vec<String>,
    /// Values for params that did not exist.
    #[serde(default)]
    pub defaults: toml::Table,
}

/// `[[command]]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandDecl {
    /// Contribution id; registry id `plugin.<plugin-id>.<id>`.
    pub id: String,
    /// Default display name.
    pub name: String,
    /// `native` or `script`.
    pub implementation: String,
    /// Script: exported function name.
    #[serde(default)]
    pub entry: Option<String>,
    /// JSON Schema of the arguments (package-relative, required).
    pub schema: String,
    /// Menu path (well-known English keys).
    #[serde(default)]
    pub menu: Option<String>,
    /// Default shortcut per workspace.
    #[serde(default)]
    pub shortcut: BTreeMap<String, String>,
    /// Description (also the MCP tool description).
    #[serde(default)]
    pub description: String,
}

/// `[[automation]]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutomationDecl {
    /// Contribution id; registered as command `script.<plugin-id>.<id>`.
    pub id: String,
    /// Default display name.
    pub name: String,
    /// Exported function name.
    pub entry: String,
    /// Menu path.
    #[serde(default)]
    pub menu: Option<String>,
    /// Description.
    #[serde(default)]
    pub description: String,
}

/// `[[preset]]` and `[[template]]`: a file that is there to be used as it is.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileDecl {
    /// Contribution id.
    pub id: String,
    /// Default display name.
    pub name: String,
    /// The file (package-relative).
    pub file: String,
    /// Where the market lists it, of the categories of its kind (API 1.1).
    #[serde(default)]
    pub category: Option<String>,
    /// Description.
    #[serde(default)]
    pub description: String,
}

/// What a `[[preset]]` can be: BAE's own and After Effects'.
pub const PRESET_EXTENSIONS: &[&str] = &["baepreset", "ffx"];
/// What a `[[template]]` can be.
pub const TEMPLATE_EXTENSIONS: &[&str] = &["bae", "baez"];
/// What the pictures of `[market]` can be.
pub const PICTURE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "webp"];

/// A web page served from the package, in its own dockable panel.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelDecl {
    /// Contribution id.
    pub id: String,
    /// Title in Window > Extensions.
    pub name: String,
    /// The HTML file relative to the package root.
    pub page: String,
}

// Each site is also a single source expression in a Content-Security-Policy
// header. Only ASCII DNS names (including punycode) and optional ports.
fn panel_origin(site: &str) -> bool {
    let Some(address) = site.strip_prefix("https://") else {
        return false;
    };
    let host = match address.split_once(':') {
        Some((host, port))
            if port.bytes().all(|b| b.is_ascii_digit())
                && port.parse::<u16>().is_ok_and(|p| p > 0) =>
        {
            host
        }
        Some(_) => return false,
        None => address,
    };
    host.len() <= 253
        && host.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

/// A contribution of a kind this host version parses but does not load yet.
#[derive(Clone, Debug, Deserialize)]
pub struct OtherDecl {
    /// Contribution id.
    pub id: String,
    /// Default display name.
    pub name: String,
    /// Implementation form, if the kind has several.
    #[serde(default)]
    pub implementation: Option<String>,
    /// Every other key, kept verbatim.
    #[serde(flatten)]
    pub rest: toml::Table,
}

/// Where in `text` the value of `key` is (`a.b`, in any of the tables of an array), or the key
/// in it that `message` calls unknown. `None` if there are several.
fn place(text: &str, key: &str, message: &str) -> Option<usize> {
    use toml::de::{DeTable, DeValue};
    fn find(table: &DeTable<'_>, keys: &[&str], unknown: Option<&str>, found: &mut Vec<usize>) {
        let [first, rest @ ..] = keys else {
            let mut own = table.iter().filter(|(k, _)| unknown == Some(k.get_ref()));
            return found.extend(own.next().map(|(k, _)| k.span().start));
        };
        for (_, value) in table.iter().filter(|(k, _)| k.get_ref() == first) {
            match value.get_ref() {
                _ if rest.is_empty() && unknown.is_none() => found.push(value.span().start),
                DeValue::Table(t) => find(t, rest, unknown, found),
                DeValue::Array(items) => {
                    for item in items.iter() {
                        if let DeValue::Table(t) = item.get_ref() {
                            find(t, rest, unknown, found);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let unknown = message.strip_prefix("unknown field `");
    let unknown = unknown.and_then(|rest| rest.split('`').next());
    let keys: Vec<_> = key.split('.').filter(|k| !k.is_empty()).collect();
    let mut found = Vec::new();
    find(
        DeTable::parse(text).ok()?.get_ref(),
        &keys,
        unknown,
        &mut found,
    );
    match found[..] {
        [at] => Some(at),
        _ => None,
    }
}

/// That the manifest in `table` is for another BAE than this one, and whether nothing else in it
/// is to be read then: it is written for a later plug-in API.
fn for_another(table: &toml::Table) -> Option<(bool, ManifestError)> {
    let plugin = table.get("plugin")?.as_table()?;
    let text = |key: &str| plugin.get(key).and_then(toml::Value::as_str);
    let here = semver::Version::parse(bae_platform::VERSION).expect("BAE's own version");
    let needs = text("host")
        .filter(|text| semver::VersionReq::parse(text).is_ok_and(|needs| !needs.matches(&here)));
    let api = text("api").and_then(|text| text.parse::<ApiVersion>().ok());
    let schema = table
        .get("schema_version")
        .and_then(toml::Value::as_integer);
    let later = schema.is_some_and(|n| n > i64::from(SCHEMA_VERSION))
        || api.is_some_and(|api| {
            let known = API.check(api);
            matches!(known, Err(bae_plugin_sdk::ApiMismatch::HostTooOld { .. }))
        });
    if !later && needs.is_none() {
        return None;
    }
    let message = match needs {
        Some(needs) => format!("it is for BAE {needs}, this is {here}"),
        None => format!("it is for a newer BAE than {here}"),
    };
    let mut problem = Diagnostic::error(MANIFEST_FILE, message);
    problem.newer = Some(needs.unwrap_or_default().to_owned());
    Some((later, ManifestError(problem)))
}

/// Error returned when a manifest is not valid TOML or does not match the schema.
#[derive(Clone, Debug, thiserror::Error)]
#[error("{0}")]
pub struct ManifestError(pub Diagnostic);

impl PluginManifest {
    /// Parses a manifest. Syntax errors, wrong value types and unknown keys are
    /// reported with line and column (the latter two only with the key they are at when that
    /// is at several places).
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let error = |message: &str, at: Option<usize>| {
            let mut d = Diagnostic::error(MANIFEST_FILE, message.trim().to_owned());
            if let Some(at) = at {
                let (line, column) = line_col(text, at);
                d = d.at(line, column);
            }
            ManifestError(d)
        };
        // (By way of a table: reading each type here from the text itself takes several
        // times as much of the executable.)
        let table = toml::from_str::<toml::Table>(text)
            .map_err(|e| error(e.message(), e.span().map(|span| span.start)))?;
        // (Which BAE it is for comes before everything else: what only a later one knows is no
        // mistake of its author's.)
        let other = for_another(&table);
        if let Some((true, problem)) = other {
            return Err(problem);
        }
        table.try_into().map_err(|e: toml::de::Error| {
            if let Some((_, problem)) = other {
                return problem;
            }
            // (All that says where is the end of its text: "in `the.key`".)
            let all = e.to_string();
            let key = (all.trim_end().rsplit_once("\nin `")).map_or("", |(_, key)| key);
            let key = key.trim_end_matches('`');
            match place(text, key, e.message()) {
                None if !key.is_empty() => error(&format!("{}: {}", key, e.message().trim()), None),
                at => error(e.message(), at),
            }
        })
    }

    /// Validates everything serde cannot (spec §5.4). File existence and shader
    /// compilation are checked by [`crate::package::Package::load`].
    pub fn validate(&self) -> Vec<Diagnostic> {
        let mut v = Validator::default();
        v.manifest(self);
        v.out
    }

    /// Full id of an effect (its document `match_name`).
    pub fn effect_full_id(&self, effect: &EffectDecl) -> String {
        id::full_id(&self.plugin.id, &effect.id)
    }

    /// Every package-relative file the manifest references.
    pub fn referenced_files(&self) -> Vec<&str> {
        let mut files: Vec<&str> = Vec::new();
        files.extend(self.plugin.icon.as_deref());
        if let Some(native) = &self.native {
            files.extend(native.libraries.values().map(String::as_str));
        }
        if let Some(script) = &self.script {
            files.push(&script.entry);
        }
        files.extend(self.exports.wgsl.iter().map(String::as_str));
        files.extend(self.exports.js.iter().map(String::as_str));
        for e in &self.effects {
            files.extend(e.shader.as_deref());
            files.extend(
                e.includes
                    .iter()
                    .map(String::as_str)
                    .filter(|p| !p.starts_with("plugin:")),
            );
        }
        files.extend(self.commands.iter().map(|c| c.schema.as_str()));
        files.extend(self.panels.iter().map(|p| p.page.as_str()));
        let own = self.presets.iter().chain(&self.templates);
        files.extend(own.map(|f| f.file.as_str()));
        if let Some(market) = &self.market {
            files.extend(market.cover.as_deref());
            files.extend(market.screenshots.iter().map(String::as_str));
        }
        files
    }

    /// The kinds of things in it, by their ids in the market (docs/plugins/market-kinds.md), in the
    /// order in which one of them is what the plug-in mainly is.
    pub fn kinds(&self) -> Vec<&'static str> {
        let transition = |e: &&EffectDecl| e.category == TRANSITION;
        let (transitions, effects): (Vec<_>, Vec<_>) = self.effects.iter().partition(transition);
        let kinds = [
            ("script", self.commands.len() + self.automations.len()),
            ("panel", self.panels.len()),
            ("effect", effects.len()),
            ("transition", transitions.len()),
            ("template", self.templates.len()),
            ("preset", self.presets.len()),
        ];
        let there = kinds.into_iter().filter(|(_, n)| *n > 0);
        there.map(|(kind, _)| kind).collect()
    }

    /// Where the market lists it: a kind and maybe one of its categories, the main place first.
    pub fn shelves(&self) -> Vec<(&str, Option<String>)> {
        let mut all: Vec<(&str, Option<String>)> = Vec::new();
        let market = self.market.as_ref();
        let kinds = self.kinds();
        let main = market.and_then(|m| m.kind.as_deref());
        let main = main.or_else(|| kinds.first().copied());
        // (The categories of API 1.0 are others.)
        let given = market.filter(|_| is_1_1(self.plugin.api));
        if let (Some(main), Some(market)) = (main, given) {
            all.push((main, Some(market.category.clone())));
        }
        let of = |kind: &'static str| -> Vec<(&str, Option<String>)> {
            let files = match kind {
                "effect" => {
                    let effects = self.effects.iter().filter(|e| e.category != TRANSITION);
                    return effects.map(|e| (kind, category_id(&e.category))).collect();
                }
                "preset" => &self.presets,
                "template" => &self.templates,
                _ => return vec![(kind, None)],
            };
            files.iter().map(|f| (kind, f.category.clone())).collect()
        };
        all.extend(kinds.into_iter().flat_map(of));
        all.sort_by_key(|(kind, _)| Some(*kind) != main);
        let mut places: Vec<(&str, Option<String>)> = Vec::new();
        for place in &all {
            // (Where a category of a kind is known, the kind alone says nothing.)
            let known = place.1.is_none() && all.iter().any(|(k, c)| *k == place.0 && c.is_some());
            if !known && !places.contains(place) {
                places.push(place.clone());
            }
        }
        places
    }

    /// Whether a BAE of `version` on `platform` can run it, and if not, why.
    pub fn fits(&self, version: &semver::Version, platform: Option<&str>) -> Result<(), Misfit> {
        if let Some(needs) = &self.plugin.host
            && !needs.matches(version)
        {
            return Err(Misfit::Version(needs.to_string()));
        }
        let platforms = &self.plugin.platforms;
        if !platforms.is_empty() && !platform.is_some_and(|p| platforms.iter().any(|q| p == q)) {
            return Err(Misfit::Platform(platforms.join(", ")));
        }
        Ok(())
    }
}

/// Why a plug-in is not for this BAE ([`PluginManifest::fits`]).
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Misfit {
    /// It needs another version (the requirement).
    #[error("it needs BAE {0}")]
    Version(String),
    /// It is for other systems.
    #[error("it is only for {0}")]
    Platform(String),
}

/// 1-based line and column of byte `offset` in `text`.
pub(crate) fn line_col(text: &str, offset: usize) -> (u32, u32) {
    let offset = offset.min(text.len());
    let prefix = &text[..offset];
    let line = prefix.matches('\n').count() + 1;
    let col = offset - prefix.rfind('\n').map_or(0, |p| p + 1) + 1;
    (line as u32, col as u32)
}

#[derive(Default)]
struct Validator {
    out: Vec<Diagnostic>,
    context: String,
}

impl Validator {
    fn err(&mut self, message: impl Into<String>) {
        self.out
            .push(Diagnostic::error(MANIFEST_FILE, message).in_context(self.context.clone()));
    }

    fn warn(&mut self, message: impl Into<String>) {
        self.out
            .push(Diagnostic::warning(MANIFEST_FILE, message).in_context(self.context.clone()));
    }

    fn check(&mut self, r: Result<(), String>) {
        if let Err(e) = r {
            self.err(e);
        }
    }

    fn path(&mut self, path: &str) {
        self.check(id::check_package_path(path));
    }

    fn manifest(&mut self, m: &PluginManifest) {
        if m.schema_version != SCHEMA_VERSION {
            self.err(format!(
                "schema_version {} is not supported (this host reads {SCHEMA_VERSION})",
                m.schema_version
            ));
        }
        self.plugin(&m.plugin);
        self.sections(m);

        let mut ids: BTreeSet<(&'static str, String)> = BTreeSet::new();
        let mut unique = |v: &mut Self, table: &'static str, cid: &str| {
            v.context = format!("{table} \"{cid}\"");
            v.check(id::check_contribution_id(cid));
            if !ids.insert((table, cid.to_owned())) {
                v.err(format!("duplicate {table} id `{cid}`"));
            }
        };
        for e in &m.effects {
            unique(self, "effect", &e.id);
            self.effect(e);
        }
        for c in &m.commands {
            unique(self, "command", &c.id);
            self.command(c);
        }
        for a in &m.automations {
            unique(self, "automation", &a.id);
            if a.entry.trim().is_empty() {
                self.err("automation scripts need an exported function name");
            }
            if m.script.is_none() {
                self.err("automation scripts need a [script] table with the entry module");
            }
        }
        if !m.panels.is_empty() {
            self.context = "[plugin]".into();
            for site in &m.permissions.network {
                if !panel_origin(site) {
                    self.err("network entries must be exact HTTPS origins");
                }
            }
        }
        for panel in &m.panels {
            unique(self, "panel", &panel.id);
            if panel.name.trim().is_empty() {
                self.err("a panel needs a name");
            }
            if id::check_package_path(&panel.page).is_err()
                || !panel.page.ends_with(".html")
                || panel.page.contains(['?', '#', '%'])
                || panel.page.chars().any(char::is_control)
            {
                self.err("page must be a package-relative .html file");
            }
        }
        let others: [(&'static str, &Vec<OtherDecl>); 8] = [
            ("shape_operator", &m.shape_operators),
            ("text_selector", &m.text_selectors),
            ("importer", &m.importers),
            ("exporter", &m.exporters),
            ("codec", &m.codecs),
            ("workspace", &m.workspaces),
            ("keymap", &m.keymaps),
            ("expression_library", &m.expression_libraries),
        ];
        for (table, list) in others {
            for o in list {
                unique(self, table, &o.id);
                self.warn(format!(
                    "[[{table}]] contributions are parsed but not loaded by plugin API {}",
                    ApiVersion::CURRENT
                ));
            }
        }
        let files = [
            ("preset", &m.presets, PRESET_EXTENSIONS),
            ("template", &m.templates, TEMPLATE_EXTENSIONS),
        ];
        for (table, list, extensions) in files {
            for f in list {
                unique(self, table, &f.id);
                if f.name.trim().is_empty() {
                    self.err("name must not be empty");
                }
                self.path(&f.file);
                self.extension(&f.file, extensions);
            }
        }
        if let Some(market) = &m.market {
            self.market(market, is_1_1(m.plugin.api));
        }
        self.since_1_1(m);
        self.context.clear();
        let any = m.effects.len()
            + m.commands.len()
            + m.automations.len()
            + m.panels.len()
            + m.presets.len()
            + m.templates.len()
            + others.iter().map(|(_, l)| l.len()).sum::<usize>();
        if any == 0 {
            self.warn("the plugin declares no contributions");
        }
    }

    fn extension(&mut self, path: &str, one_of: &[&str]) {
        let ext = path.rsplit_once('.').map_or("", |(_, ext)| ext);
        if !one_of.contains(&ext) {
            self.err(format!("`{path}` must be a .{} file", one_of.join(", .")));
        }
    }

    /// What only a manifest of API 1.1 may have, and what one has to have.
    fn since_1_1(&mut self, m: &PluginManifest) {
        let files = [("preset", &m.presets), ("template", &m.templates)];
        let categories = files.iter().flat_map(|(table, list)| {
            let with = list.iter().filter_map(|f| f.category.as_deref());
            with.map(|category| (*table, category))
        });
        let categories: Vec<(&str, &str)> = categories.collect();
        let kind = m.market.as_ref().and_then(|market| market.kind.as_deref());
        if !is_1_1(m.plugin.api) {
            if !m.panels.is_empty() {
                self.context = "[[panel]]".into();
                self.err("[[panel]] needs api = \"1.1\" in [plugin]");
            }
            self.context = "[market]".into();
            if kind.is_some() {
                self.err("`kind` needs api = \"1.1\" in [plugin]");
            }
            self.context.clear();
            for (table, _) in &categories {
                self.err(format!(
                    "`category` in [[{table}]] needs api = \"1.1\" in [plugin]"
                ));
            }
            return;
        }
        self.context = "[plugin]".into();
        // (A build from before that release is one of the older ones by its number.)
        let here = semver::Version::parse(bae_platform::VERSION).expect("BAE's own version");
        let older =
            |host: &semver::VersionReq| here > LAST_WITHOUT_1_1 && host.matches(&LAST_WITHOUT_1_1);
        if m.plugin.host.as_ref().is_none_or(older) {
            self.err("api = \"1.1\" needs `host = \">=0.2.14\"`: an older BAE cannot read it");
        }
        if m.native.is_some() {
            self.err("native plug-ins are of api = \"1.0\"");
        }
        for effect in &m.effects {
            if !crate::advice::EFFECT_CATEGORIES.contains(&effect.category.as_str()) {
                self.context = format!("effect \"{}\"", effect.id);
                self.err(format!(
                    "unknown category `{}`, expected one of {}",
                    effect.category,
                    crate::advice::EFFECT_CATEGORIES.join(", ")
                ));
            }
        }
        self.context.clear();
        for (_, category) in categories {
            self.check(id::check_category_id(category));
        }
        if let Some(kind) = kind
            && !m.kinds().contains(&kind)
        {
            self.context = "[market]".into();
            self.err(format!(
                "kind `{kind}`: there is nothing of it in the plug-in, only {}",
                m.kinds().join(", ")
            ));
        }
    }

    fn market(&mut self, m: &MarketInfo, is_1_1: bool) {
        self.context = "[market]".into();
        if is_1_1 {
            self.check(id::check_category_id(&m.category));
        } else if !MARKET_CATEGORIES.contains(&m.category.as_str()) {
            self.err(format!(
                "unknown category `{}`, expected one of {}",
                m.category,
                MARKET_CATEGORIES.join(", ")
            ));
        }
        for picture in m.cover.iter().chain(&m.screenshots) {
            self.path(picture);
            self.extension(picture, PICTURE_EXTENSIONS);
        }
        if let Some(repository) = &m.repository
            && !repository.starts_with("https://")
        {
            self.err(format!(
                "repository `{repository}` must begin with https://"
            ));
        }
    }

    fn plugin(&mut self, p: &PluginInfo) {
        self.context = "[plugin]".into();
        self.check(id::check_plugin_id(&p.id));
        if p.name.trim().is_empty() {
            self.err("name must not be empty");
        }
        if let Err(e) = API.check(p.api) {
            self.err(format!("api = \"{}\": {e}", p.api));
        }
        for platform in &p.platforms {
            if !id::PLATFORM_KEYS.contains(&platform.as_str()) {
                self.err(format!("unknown platform key `{platform}`"));
            }
        }
        for r in &p.replaces {
            self.check(id::check_plugin_id(r));
        }
        if let Some(icon) = &p.icon {
            self.path(icon);
        }
    }

    fn sections(&mut self, m: &PluginManifest) {
        let native_used = m
            .effects
            .iter()
            .any(|e| e.implementation == EffectImplementation::Native)
            || m.commands.iter().any(|c| c.implementation == "native");
        let script_used =
            m.commands.iter().any(|c| c.implementation == "script") || !m.automations.is_empty();
        self.context = "[native]".into();
        match &m.native {
            Some(n) => {
                if !native_used {
                    self.warn("[native] is present but no contribution is native");
                }
                if let Some(entry) = &n.entry
                    && entry != "bae_plugin_entry"
                {
                    self.err("entry must be `bae_plugin_entry` in plugin API 0.x and 1.x");
                }
                if n.libraries.is_empty() && native_used {
                    self.err("[native.libraries] must name a library for at least one platform");
                }
                for (platform, path) in &n.libraries {
                    if !id::PLATFORM_KEYS.contains(&platform.as_str()) {
                        self.err(format!("unknown platform key `{platform}`"));
                    }
                    self.path(path);
                }
            }
            None if native_used => {
                self.err("native contributions need a [native] table with libraries");
            }
            None => {}
        }
        self.context = "[script]".into();
        match &m.script {
            Some(s) => {
                self.path(&s.entry);
                if s.memory_limit_mb.is_some_and(|mb| mb == 0 || mb > 1024) {
                    self.err("memory_limit_mb must be 1..=1024");
                }
                if !script_used {
                    self.warn("[script] is present but no contribution is a script");
                }
            }
            None if script_used => {
                self.err("script contributions need a [script] table with the entry module")
            }
            None => {}
        }
        self.context = "[dependencies]".into();
        for dep in m.dependencies.keys() {
            self.check(id::check_plugin_id(dep));
            if *dep == m.plugin.id {
                self.err("a plugin cannot depend on itself");
            }
        }
        self.context = "[exports]".into();
        for p in m.exports.wgsl.iter().chain(&m.exports.js) {
            self.path(p);
        }
    }

    fn command(&mut self, c: &CommandDecl) {
        match c.implementation.as_str() {
            "script" => {
                if c.entry.as_deref().is_none_or(|name| name.trim().is_empty()) {
                    self.err("script commands need `entry` (the exported function)");
                }
            }
            "native" => {}
            other => self.err(format!(
                "implementation `{other}` is not allowed for commands (native, script)"
            )),
        }
        self.path(&c.schema);
        if !c.schema.ends_with(".json") {
            self.warn("schema should be a .json file");
        }
    }

    fn effect(&mut self, e: &EffectDecl) {
        let base = self.context.clone();
        if e.name.trim().is_empty() {
            self.err("name must not be empty");
        }
        let wgsl = e.implementation == EffectImplementation::Wgsl;
        if wgsl {
            self.declarative(e);
        } else {
            let declarative_keys = [
                ("shader", e.shader.is_some()),
                ("includes", !e.includes.is_empty()),
                ("features", !e.features.is_empty()),
                ("style", e.style.is_some()),
                ("entry", e.entry.is_some()),
                ("identity_when", e.identity_when.is_some()),
                ("cost", e.cost.is_some()),
                ("roi", e.roi.is_some()),
                ("texture", !e.textures.is_empty()),
                ("pass", !e.passes.is_empty()),
            ];
            for (key, present) in declarative_keys {
                if present {
                    self.err(format!(
                        "`{key}` is only valid for implementation = \"wgsl\""
                    ));
                }
            }
            if e.devices.is_empty() {
                self.warn("devices is empty; native effects should list \"cpu\" and/or \"gpu\"");
            }
        }
        if wgsl && (e.threading.is_some() || !e.devices.is_empty()) {
            self.err("threading/devices are only valid for native effects (WGSL effects are always concurrent GPU effects)");
        }
        if e.has_flag(EffectFlag::InPlace) && wgsl {
            self.err("`in-place` only applies to native CPU effects");
        }

        // Parameters.
        let mut ids = BTreeSet::new();
        let mut keys = BTreeSet::new();
        let mut groups: Vec<&str> = Vec::new();
        let mut open_groups = Vec::<&str>::new();
        let mut progress = 0;
        for p in &e.params {
            self.context = format!("{base}, param \"{}\"", p.key);
            self.check(id::check_param_key(&p.key));
            if p.id == 0 || p.id > i32::MAX as u32 {
                self.err("id must be 1..=2147483647");
            }
            if !ids.insert(p.id) {
                self.err(format!("duplicate param id {}", p.id));
            }
            if !keys.insert(p.key.as_str()) {
                self.err(format!("duplicate param key `{}`", p.key));
            }
            if p.name.trim().is_empty() {
                self.err("name must not be empty");
            }
            if p.has_flag(ParamFlag::TransitionProgress) {
                progress += 1;
                if p.ty != ParamType::Float {
                    self.err("the transition-progress param must be a float");
                }
            }
            // Group membership: members follow their group contiguously.
            if let Some(parent) = p.group.as_deref() {
                if let Some(index) = open_groups.iter().position(|&key| key == parent) {
                    open_groups.truncate(index + 1);
                } else if groups.contains(&parent) {
                    self.err(format!("params of group `{parent}` must directly follow the group param (contiguously)"));
                } else {
                    self.err(format!(
                        "group `{parent}` is not a group param defined before this one"
                    ));
                }
            } else {
                open_groups.clear();
            }
            if p.ty == ParamType::Group {
                match p.end_id {
                    None => self.err("group params need `end_id` (the stable id of the group end, AE counts it as a parameter)"),
                    Some(end) => {
                        if end == 0 || end > i32::MAX as u32 {
                            self.err("end_id must be 1..=2147483647");
                        }
                        if !ids.insert(end) {
                            self.err(format!("duplicate param id {end} (end_id)"));
                        }
                    }
                }
                groups.push(&p.key);
                open_groups.push(&p.key);
            }
            self.param(e, p);
        }
        self.context = base.clone();
        match e.class {
            EffectClass::Transition if progress != 1 => self.err(
                "transitions need exactly one float param with the `transition-progress` flag",
            ),
            EffectClass::Filter | EffectClass::Generator if progress != 0 => {
                self.err("`transition-progress` is only valid for transitions")
            }
            _ => {}
        }

        // Migrations.
        for mig in &e.migrations {
            for new in mig.rename.values() {
                if e.param(new).is_none() {
                    self.err(format!("migration renames to unknown param `{new}`"));
                }
            }
            for key in mig.defaults.keys() {
                if e.param(key).is_none() {
                    self.err(format!("migration default for unknown param `{key}`"));
                }
            }
        }
        self.context = base;
    }

    fn param(&mut self, e: &EffectDecl, p: &ParamDecl) {
        let t = p.ty;
        let wgsl = e.implementation == EffectImplementation::Wgsl;
        // Keys allowed per type.
        let numeric = matches!(t, ParamType::Float | ParamType::Int);
        let allowed: &[(&str, bool)] = &[
            ("range", p.range.is_some() && !numeric),
            ("slider", p.slider.is_some() && !numeric),
            ("precision", p.precision.is_some() && t != ParamType::Float),
            ("display", p.display.is_some() && !numeric),
            (
                "label",
                p.label.is_some() && !matches!(t, ParamType::Checkbox | ParamType::Button),
            ),
            ("alpha", p.alpha.is_some() && t != ParamType::Color),
            (
                "relative",
                p.relative.is_some() && !matches!(t, ParamType::Point | ParamType::Point3d),
            ),
            ("choices", p.choices.is_some() && t != ParamType::Popup),
            ("collapsed", p.collapsed.is_some() && t != ParamType::Group),
            ("end_id", p.end_id.is_some() && t != ParamType::Group),
            (
                "max_length",
                p.max_length.is_some() && t != ParamType::String,
            ),
            ("multiline", p.multiline.is_some() && t != ParamType::String),
            (
                "extensions",
                p.extensions.is_some() && t != ParamType::Asset,
            ),
        ];
        for (key, bad) in allowed {
            if *bad {
                self.err(format!("`{key}` is not valid for {t} params"));
            }
        }
        match t {
            ParamType::String | ParamType::Asset => self.err(format!(
                "{t} params are reserved; the plugin API 1.0 document model has no {t} parameter values yet"
            )),
            // A disabled path can preserve imported mask references as metadata.
            ParamType::Path if p.has_flag(ParamFlag::Disabled) => {}
            // UI-only arbitrary data has no shader uniform.
            ParamType::Arbitrary if p.has_flag(ParamFlag::UiOnly) => {}
            ParamType::Arbitrary | ParamType::Path if wgsl => {
                self.err(format!("{t} params are only available to native effects"))
            }
            ParamType::Group | ParamType::Button if p.default.is_some() => {
                self.err(format!("{t} params have no value (remove `default`)"))
            }
            _ => {}
        }
        if numeric {
            let [lo, hi] = p.valid_range();
            if !(lo.is_finite() && hi.is_finite() && lo <= hi) {
                self.err("range must be [min, max] with min <= max");
            }
            if let Some([slo, shi]) = p.slider
                && !(slo <= shi && slo >= lo && shi <= hi)
            {
                self.err("slider must lie within range");
            }
            if t == ParamType::Int && (lo.fract() != 0.0 || hi.fract() != 0.0) {
                self.err("int ranges must be integers");
            }
        }
        if let Some(d) = &p.default {
            self.default_value(p, d);
        }
        if t == ParamType::Popup {
            match &p.choices {
                None => self.err("popup params need `choices`"),
                Some(c) if c.is_empty() => self.err("choices must not be empty"),
                Some(c) => {
                    if c.iter().any(|s| s.trim().is_empty()) {
                        self.err("choice labels must not be empty");
                    }
                }
            }
        }
    }

    fn default_value(&mut self, p: &ParamDecl, d: &toml::Value) {
        let t = p.ty;
        let nums = numbers(d);
        let want = |n: usize| nums.as_ref().is_some_and(|v| v.len() == n);
        match t {
            ParamType::Float | ParamType::Int | ParamType::Angle => {
                let scalar = matches!(d, toml::Value::Integer(_) | toml::Value::Float(_));
                if !scalar {
                    self.err(format!("default of a {t} param must be a number"));
                    return;
                }
                let x = nums.unwrap()[0];
                if t == ParamType::Int && !matches!(d, toml::Value::Integer(_)) {
                    self.err("default of an int param must be an integer");
                }
                if t != ParamType::Angle {
                    let [lo, hi] = p.valid_range();
                    if !(lo..=hi).contains(&x) {
                        self.err(format!("default {x} is outside range [{lo}, {hi}]"));
                    }
                }
            }
            ParamType::Checkbox => {
                if !matches!(d, toml::Value::Boolean(_)) {
                    self.err("default of a checkbox must be true or false");
                }
            }
            ParamType::Color => {
                if !(want(3) || want(4)) {
                    self.err("default of a color must be [r, g, b] or [r, g, b, a]");
                }
            }
            ParamType::Point => {
                if !want(2) {
                    self.err("default of a point must be [x, y]");
                }
            }
            ParamType::Point3d => {
                if !want(3) {
                    self.err("default of a point3d must be [x, y, z]");
                }
            }
            ParamType::Popup => match d {
                toml::Value::Integer(i) => {
                    let n = p.choices.as_ref().map_or(0, Vec::len) as i64;
                    if *i < 1 || *i > n {
                        self.err(format!(
                            "default {i} must be a 1-based choice index (1..={n})"
                        ));
                    }
                }
                _ => self.err("default of a popup must be a 1-based choice index"),
            },
            ParamType::Layer => match d {
                toml::Value::String(s) if s == "none" || s == "self" => {}
                _ => self.err("default of a layer param must be \"none\" or \"self\""),
            },
            _ => {}
        }
    }

    fn declarative(&mut self, e: &EffectDecl) {
        let style = e.shader_style();
        match &e.shader {
            Some(s) => self.path(s),
            None => self.err("declarative effects need `shader`"),
        }
        for inc in &e.includes {
            if let Some(rest) = inc.strip_prefix("plugin:") {
                match rest.split_once('/') {
                    Some((pid, path)) => {
                        self.check(id::check_plugin_id(pid));
                        self.path(path);
                    }
                    None => self.err(format!(
                        "include `{inc}` must be `plugin:<plugin-id>/<path>`"
                    )),
                }
            } else {
                self.path(inc);
            }
        }
        for f in &e.features {
            if f != "f16" {
                self.err(format!("unknown WGSL feature `{f}` (allowed: f16)"));
            }
        }
        // Expressions.
        let scalar_keys: Vec<&str> = e
            .params
            .iter()
            .filter(|p| p.ty.is_scalar())
            .map(|p| p.key.as_str())
            .collect();
        let expr = |v: &mut Self, what: &str, src: &str| {
            if let Err(err) = Expr::parse(src, &scalar_keys) {
                v.err(format!("{what} `{src}`: {err}"));
            }
        };
        if let Some(src) = &e.identity_when {
            expr(self, "identity_when", src);
        }
        if let Some(src) = &e.cost {
            expr(self, "cost", src);
        }
        for src in e.passes.iter().filter_map(|pass| pass.when.as_ref()) {
            expr(self, "when", src);
        }
        if let Some(roi) = &e.roi {
            for (name, src) in [
                ("read", &roi.read),
                ("read_left", &roi.read_left),
                ("read_right", &roi.read_right),
                ("read_top", &roi.read_top),
                ("read_bottom", &roi.read_bottom),
            ] {
                if let Some(src) = src {
                    expr(self, name, src);
                }
            }
            if let Some([w, h]) = &roi.size {
                expr(self, "output width", w);
                expr(self, "output height", h);
            }
            if style == ShaderStyle::Pixel {
                let margins = roi.margin_sources().iter().any(Option::is_some);
                let remove = match (roi.whole_input, margins) {
                    (true, true) => Some("whole_input and the read margins"),
                    (true, false) => Some("whole_input"),
                    (false, true) => Some("the read margins"),
                    (false, false) => None,
                };
                if let Some(remove) = remove {
                    self.err(format!(
                        "pixel-style effects read only their own pixel; remove {remove} or use style = \"compute\""
                    ));
                }
            }
        }
        if e.class == EffectClass::Transition && style == ShaderStyle::Pixel {
            self.err("transitions read `to`; use style = \"compute\"");
        }

        // Styles, passes and textures.
        match style {
            ShaderStyle::Pixel => {
                if !e.passes.is_empty() || !e.textures.is_empty() {
                    self.err("pixel style cannot have [[effect.pass]] or [[effect.texture]]");
                }
                let entry = e.pixel_entry();
                if !is_wgsl_ident(&entry) {
                    self.err(format!("entry `{entry}` is not a WGSL identifier"));
                }
                if e.params.iter().any(|p| p.ty == ParamType::Layer) {
                    self.err(
                        "layer params need style = \"compute\" (pixel functions read no textures)",
                    );
                }
            }
            ShaderStyle::Compute => {
                if e.entry.is_some() {
                    self.err("`entry` is only for pixel style; compute style names entry points in [[effect.pass]]");
                }
                if e.passes.is_empty() {
                    self.err("compute style needs at least one [[effect.pass]]");
                }
                let mut names = BTreeSet::new();
                for t in &e.textures {
                    self.check(id::check_texture_name(&t.name));
                    if !names.insert(t.name.as_str()) {
                        self.err(format!("duplicate texture `{}`", t.name));
                    }
                    if e.param(&t.name).is_some() {
                        self.err(format!("texture `{}` has the same name as a param", t.name));
                    }
                    if t.scale != 1.0 {
                        self.err(format!(
                            "texture `{}`: scale is reserved; plugin API 1.0 supports only scale = 1.0",
                            t.name
                        ));
                    }
                }
                let layer_keys: BTreeSet<&str> = e
                    .params
                    .iter()
                    .filter(|p| p.ty == ParamType::Layer)
                    .map(|p| p.key.as_str())
                    .collect();
                let mut written: BTreeSet<&str> = BTreeSet::new();
                for (i, pass) in e.passes.iter().enumerate() {
                    let n = i + 1;
                    if !is_wgsl_ident(&pass.entry) {
                        self.err(format!(
                            "pass {n}: entry `{}` is not a WGSL identifier",
                            pass.entry
                        ));
                    }
                    for r in &pass.reads {
                        let r = r.as_str();
                        let known = r == "input"
                            || (r == "to" && e.class == EffectClass::Transition)
                            || layer_keys.contains(r)
                            || names.contains(r);
                        if !known {
                            self.err(format!("pass {n} reads unknown source `{r}`"));
                        } else if names.contains(r) && !written.contains(r) {
                            self.err(format!(
                                "pass {n} reads texture `{r}` before a pass writes it"
                            ));
                        }
                        if r == pass.writes {
                            self.err(format!("pass {n} reads its own target `{r}`"));
                        }
                    }
                    let w = pass.writes.as_str();
                    if w != "output" && !names.contains(w) {
                        self.err(format!("pass {n} writes unknown target `{w}`"));
                    } else if w != "output" && pass.when.is_some() {
                        let mut readers =
                            e.passes.iter().filter(|p| p.reads.iter().any(|r| r == w));
                        if readers.any(|reader| reader.when != pass.when) {
                            self.err(format!(
                                "pass {n}: the passes that read `{w}` need the same `when`"
                            ));
                        }
                    }
                    written.insert(w);
                }
                if let Some(last) = e.passes.last()
                    && last.writes != "output"
                {
                    self.err("the last pass must write `output`");
                }
                for t in &e.textures {
                    if !written.contains(t.name.as_str()) {
                        self.warn(format!("texture `{}` is never written", t.name));
                    }
                }
            }
        }
    }
}

/// `true` for a plain WGSL identifier (ASCII subset).
pub(crate) fn is_wgsl_ident(s: &str) -> bool {
    let mut chars = s.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && s != "_"
        && !s.starts_with("__")
}

fn de_version<'de, D: Deserializer<'de>>(d: D) -> Result<semver::Version, D::Error> {
    let s = String::deserialize(d)?;
    semver::Version::parse(&s)
        .map_err(|e| serde::de::Error::custom(format!("invalid version `{s}`: {e}")))
}

fn de_req<'de, D: Deserializer<'de>>(d: D) -> Result<semver::VersionReq, D::Error> {
    let s = String::deserialize(d)?;
    semver::VersionReq::parse(&s)
        .map_err(|e| serde::de::Error::custom(format!("invalid version requirement `{s}`: {e}")))
}

fn de_opt_req<'de, D: Deserializer<'de>>(d: D) -> Result<Option<semver::VersionReq>, D::Error> {
    de_req(d).map(Some)
}

fn de_api<'de, D: Deserializer<'de>>(d: D) -> Result<ApiVersion, D::Error> {
    let s = String::deserialize(d)?;
    s.parse().map_err(serde::de::Error::custom)
}
