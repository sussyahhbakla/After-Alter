//! Source Text, including the complete style state stored at each hold key.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::ops::Range;

use crate::read::{fields, tokens};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BaselineOption {
    #[default]
    Normal,
    Superscript,
    Subscript,
}

tokens!(BaselineOption: Normal = "normal", Superscript = "superscript", Subscript = "subscript");

/// Composition axes of a text layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LineOrientation {
    #[default]
    Horizontal,
    Vertical,
}

tokens!(LineOrientation: Horizontal = "horizontal", Vertical = "vertical");

/// Per-character treatment of half-width text in a vertical layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BaselineDirection {
    #[default]
    Default,
    UprightRoman,
    TateChuYoko,
}

tokens!(BaselineDirection:
    Default = "default",
    UprightRoman = "upright_roman",
    TateChuYoko = "tate_chu_yoko",
);

/// How a text stroke's corners join (Character panel menu ▸ Line Join).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TextJoin {
    #[default]
    Miter,
    Round,
    Bevel,
}

tokens!(TextJoin: Miter = "miter", Round = "round", Bevel = "bevel");

/// Character panel ▸ Kerning's automatic modes (AE's `autoKernType`).
/// Optical is laid out with the font's pairs, as Metrics, for now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AutoKern {
    #[default]
    Metrics,
    Optical,
    None,
}

tokens!(AutoKern: Metrics = "metrics", Optical = "optical", None = "none");

/// The digits a font shows for 0–9 (AE's `digitSet`); its Hindi digits are
/// [`TextStyle::hindi_digits`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DigitSet {
    #[default]
    Default,
    Arabic,
    Farsi,
    ArabicRtl,
}

tokens!(DigitSet:
    Default = "default",
    Arabic = "arabic",
    Farsi = "farsi",
    ArabicRtl = "arabic_rtl",
);

/// Where a text box has its lines when there is more room than they need
/// (AE's `boxVerticalAlignment`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BoxAlign {
    #[default]
    Top,
    Center,
    Bottom,
    /// The first line at the top, the last at the bottom, the others evenly
    /// between.
    Justify,
}

tokens!(BoxAlign: Top = "top", Center = "center", Bottom = "bottom", Justify = "justify");

/// How far the first baseline of a text box is from its top (AE's
/// `boxFirstBaselineAlignment`): the height of this in its largest letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FirstBaseline {
    /// Nothing: at the top.
    Minimum,
    /// The ascender of small letters.
    #[default]
    Ascent,
    CapHeight,
    Leading,
    XHeight,
    /// The em box, around the middle of the capitals.
    EmBox,
    /// The top of the font's bounding box.
    Legacy,
    /// The em box less an em.
    MinimumAsian,
    TypoAscent,
}

tokens!(FirstBaseline:
    Minimum = "minimum",
    Ascent = "ascent",
    CapHeight = "cap_height",
    Leading = "leading",
    XHeight = "x_height",
    EmBox = "em_box",
    Legacy = "legacy",
    MinimumAsian = "minimum_asian",
    TypoAscent = "typo_ascent",
);

/// The settings of a text box besides its place and size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, JsonSchema)]
#[serde(default)]
pub struct TextBox {
    /// Room left free inside each edge, in pixels.
    #[serde(skip_serializing_if = "is_zero_f64")]
    pub inset: f64,
    #[serde(skip_serializing_if = "is_default")]
    pub align: BoxAlign,
    #[serde(skip_serializing_if = "is_default")]
    pub first_baseline: FirstBaseline,
    /// The first baseline is at least this far from the top; 0: anywhere.
    #[serde(skip_serializing_if = "is_zero_f64")]
    pub first_baseline_min: f64,
}

fields!(TextBox = TextBox::default();
    inset align first_baseline first_baseline_min;
    needs; within);

/// The order of a text layer's fills and strokes (AE: Text > More Options >
/// Fill & Stroke, also the last two items of the Character panel's stroke
/// menu); the layer attribute `text:fill_and_stroke`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FillAndStroke {
    /// Each character's own order (its `stroke_over_fill`), character by
    /// character (AE: Per Character Palette).
    #[default]
    PerCharacter,
    /// Every character's stroke first, then every fill.
    AllFillsOverAllStrokes,
    /// Every fill first, then every stroke.
    AllStrokesOverAllFills,
}

impl FillAndStroke {
    /// The attribute's tokens, in AE's menu order.
    pub const TOKENS: &[&str] = &[
        "per_character",
        "all_fills_over_all_strokes",
        "all_strokes_over_all_fills",
    ];

    pub fn from_token(token: &str) -> Self {
        match token {
            "all_fills_over_all_strokes" => FillAndStroke::AllFillsOverAllStrokes,
            "all_strokes_over_all_fills" => FillAndStroke::AllStrokesOverAllFills,
            _ => FillAndStroke::PerCharacter,
        }
    }

    pub fn token(self) -> &'static str {
        Self::TOKENS[self as usize]
    }
}

/// What of a text layer an animator's rotation, scale and skew turn around
/// (AE: Text > More Options > Anchor Point Grouping); the layer attribute
/// `text:anchor_grouping`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AnchorGrouping {
    #[default]
    Character,
    Word,
    Line,
    All,
}

impl AnchorGrouping {
    /// The attribute's tokens, in AE's menu order.
    pub const TOKENS: &[&str] = &["character", "word", "line", "all"];

    pub fn from_token(token: &str) -> Self {
        match token {
            "word" => AnchorGrouping::Word,
            "line" => AnchorGrouping::Line,
            "all" => AnchorGrouping::All,
            _ => AnchorGrouping::Character,
        }
    }
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// A text layer's attribute with what its AE file says of the fonts in it besides their names
/// ([`font_kinds`]), of those that are not plain Latin ones.
pub const FONT_KINDS: &str = "ae:fonts";

/// What After Effects tells fonts apart by besides their PostScript names: the script a font is for
/// (0 Latin, 1 Japanese, 2 traditional Chinese, 3 simplified Chinese, 4 Korean, …) and the kind of its
/// outlines.
pub type FontKind = [u8; 2];

/// The fonts of a [`FONT_KINDS`]: `{"PingFangSC-Regular":[3,2]}`.
pub fn font_kinds(said: &str) -> std::collections::BTreeMap<String, FontKind> {
    serde_json::from_str(said).unwrap_or_default()
}

/// Start of a new style in Unicode scalar indices. Its end is the next start.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StyleRun<T> {
    pub start: usize,
    pub style: T,
}

#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct TextStyle {
    /// PostScript font name, e.g. `ArialMT`.
    pub font: String,
    pub font_size: f64,
    #[serde(default = "white")]
    pub fill_color: [f64; 4],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_color: Option<[f64; 4]>,
    /// The color of a stroke that is off (`stroke_color` is `None`), as AE
    /// keeps it: an animator's Stroke Opacity can bring the stroke out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stroke_off_color: Option<[f64; 4]>,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub stroke_width: f64,
    #[serde(default)]
    pub stroke_over_fill: bool,
    /// Tracking in 1/1000 em.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub tracking: f64,
    /// Leading in pixels; `None` = auto.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leading: Option<f64>,
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub baseline_shift: f64,
    /// Vertical and horizontal scale of the glyphs in percent (Character
    /// panel); 100 = as designed. Horizontal scale also widens the advances.
    #[serde(default = "hundred", skip_serializing_if = "is_hundred")]
    pub vertical_scale: f64,
    #[serde(default = "hundred", skip_serializing_if = "is_hundred")]
    pub horizontal_scale: f64,
    /// Tsume in percent (Character panel): how much of the space beside each
    /// character, on both of its sides, goes.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub tsume: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub faux_bold: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub faux_italic: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all_caps: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub small_caps: bool,
    #[serde(default)]
    pub baseline_direction: BaselineDirection,
    #[serde(default)]
    pub baseline_option: BaselineOption,
    /// Standard ligatures (Character panel menu ▸ Ligatures).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ligatures: bool,
    /// Digits drawn as Arabic-Indic ones (Hindi Digits).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hindi_digits: bool,
    /// Lines do not break inside this text (No Break).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_break: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub line_join: TextJoin,
    #[serde(default, skip_serializing_if = "is_default")]
    pub auto_kern: AutoKern,
    /// Kerning set by hand: the space after the character, in 1/1000 em. Its
    /// automatic kerning is off then.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub kerning: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub digit_set: DigitSet,
    /// With `all_caps`: All Small Caps, which looks the same (AE).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub all_small_caps: bool,
}

impl TextStyle {
    /// What a style is of which nothing is said.
    fn unsaid() -> Self {
        Self {
            font: String::new(),
            font_size: 0.,
            fill_color: white(),
            stroke_color: None,
            stroke_off_color: None,
            stroke_width: 0.,
            stroke_over_fill: false,
            tracking: 0.,
            leading: None,
            baseline_shift: 0.,
            vertical_scale: hundred(),
            horizontal_scale: hundred(),
            tsume: 0.,
            faux_bold: false,
            faux_italic: false,
            all_caps: false,
            small_caps: false,
            baseline_direction: BaselineDirection::default(),
            baseline_option: BaselineOption::default(),
            ligatures: false,
            hindi_digits: false,
            no_break: false,
            line_join: TextJoin::default(),
            auto_kern: AutoKern::default(),
            kerning: 0.,
            digit_set: DigitSet::default(),
            all_small_caps: false,
        }
    }
}

fields!(TextStyle = TextStyle::unsaid();
    font font_size fill_color stroke_color stroke_off_color stroke_width stroke_over_fill
    tracking leading baseline_shift vertical_scale horizontal_scale tsume faux_bold faux_italic
    all_caps small_caps baseline_direction baseline_option ligatures hindi_digits no_break
    line_join auto_kern kerning digit_set all_small_caps;
    needs font font_size; within);

#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(default)]
pub struct ParagraphStyle {
    pub justification: String,
    pub left_indent: f64,
    pub right_indent: f64,
    pub first_line_indent: f64,
    pub space_before: f64,
    pub space_after: f64,
    /// Punctuation hangs outside the margins (Roman Hanging Punctuation).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hanging_punctuation: bool,
    /// Leading measured from the top of one line to the next (Top-to-Top
    /// Leading); `false`: baseline to baseline (AE's Bottom-to-Bottom).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub top_leading: bool,
    /// Lines balanced over the paragraph (Adobe Every-line Composer);
    /// `false`: Single-line Composer.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub every_line: bool,
    /// Auto-hyphenate off, as AE has it. BAE hyphenates nothing.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_hyphens: bool,
    /// Right-to-left paragraph direction. Kept for AE: BAE goes by the text.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub right_to_left: bool,
}

fields!(ParagraphStyle = ParagraphStyle::default();
    justification left_indent right_indent first_line_indent space_before space_after
    hanging_punctuation top_leading every_line no_hyphens right_to_left;
    needs; within);

impl Default for ParagraphStyle {
    fn default() -> Self {
        Self {
            justification: "left".into(),
            left_indent: 0.,
            right_indent: 0.,
            first_line_indent: 0.,
            space_before: 0.,
            space_after: 0.,
            hanging_punctuation: false,
            top_leading: false,
            every_line: false,
            no_hyphens: false,
            right_to_left: false,
        }
    }
}

/// The first character and paragraph styles start at zero, including for empty
/// text. Their flat encoding also reads single-style project documents.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct TextDocument {
    pub text: String,
    #[serde(default)]
    pub line_orientation: LineOrientation,
    #[serde(flatten)]
    pub style: TextStyle,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<StyleRun<TextStyle>>,
    #[serde(flatten)]
    pub paragraph: ParagraphStyle,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub paragraphs: Vec<StyleRun<ParagraphStyle>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub box_size: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub box_position: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub text_box: TextBox,
    /// Kerning set by hand before the first character, in 1/1000 em.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub first_kerning: f64,
    /// Columns of vertical text go from left to right. Kept for AE.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub columns_left_to_right: bool,
}

impl TextDocument {
    /// What a text is of which nothing is said.
    fn unsaid() -> Self {
        Self {
            text: String::new(),
            line_orientation: LineOrientation::default(),
            style: TextStyle::unsaid(),
            runs: Vec::new(),
            paragraph: ParagraphStyle::default(),
            paragraphs: Vec::new(),
            box_size: None,
            box_position: None,
            text_box: TextBox::default(),
            first_kerning: 0.,
            columns_left_to_right: false,
        }
    }
}

fields!(TextDocument = TextDocument::unsaid();
    text line_orientation runs paragraphs box_size box_position text_box first_kerning
    columns_left_to_right;
    needs text; within style: TextStyle, paragraph: ParagraphStyle);

fn white() -> [f64; 4] {
    [1.; 4]
}
fn is_zero_f64(v: &f64) -> bool {
    *v == 0.
}
fn hundred() -> f64 {
    100.
}
fn is_hundred(v: &f64) -> bool {
    *v == 100.
}

fn at<'a, T>(first: &'a T, runs: &'a [StyleRun<T>], i: usize) -> &'a T {
    runs[..runs.partition_point(|r| r.start <= i)]
        .last()
        .map_or(first, |r| &r.style)
}

fn split<T: Clone>(first: &T, runs: &mut Vec<StyleRun<T>>, index: usize) {
    if index != 0
        && let Err(k) = runs.binary_search_by_key(&index, |r| r.start)
    {
        let style = k.checked_sub(1).map_or(first, |n| &runs[n].style).clone();
        runs.insert(
            k,
            StyleRun {
                start: index,
                style,
            },
        );
    }
}

fn merge<T: PartialEq>(first: &T, runs: &mut Vec<StyleRun<T>>) {
    runs.dedup_by(|b, a| a.style == b.style);
    if runs.first().is_some_and(|r| &r.style == first) {
        runs.remove(0);
    }
}

fn edit<T: Clone + PartialEq>(
    first: &mut T,
    runs: &mut Vec<StyleRun<T>>,
    len: usize,
    range: Range<usize>,
    mut f: impl FnMut(&mut T),
) {
    let start = range.start.min(len);
    let end = range.end.min(len);
    if start >= end && len != 0 {
        return;
    }
    if end < len {
        split(first, runs, end);
    }
    split(first, runs, start);
    if start == 0 {
        f(first);
    }
    for r in runs
        .iter_mut()
        .skip_while(|r| r.start < start)
        .take_while(|r| r.start < end)
    {
        f(&mut r.style);
    }
    merge(first, runs);
}

impl TextDocument {
    /// This text with the characters of `first`, drawn as they are there: a text that changes
    /// while a shutter is open says what it says, in the colors it has, as the shutter opens,
    /// and where its characters stand and how large they are goes on changing (AE 26.2.1).
    /// `first` itself when the two are not styled in the same parts.
    pub fn saying(&self, first: &TextDocument) -> TextDocument {
        fn alike<T>(a: &[StyleRun<T>], b: &[StyleRun<T>]) -> bool {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.start == b.start)
        }
        if !alike(&self.runs, &first.runs) || !alike(&self.paragraphs, &first.paragraphs) {
            return first.clone();
        }
        let style = |own: &TextStyle, first: &TextStyle| TextStyle {
            font_size: own.font_size,
            tracking: own.tracking,
            leading: own.leading,
            baseline_shift: own.baseline_shift,
            vertical_scale: own.vertical_scale,
            horizontal_scale: own.horizontal_scale,
            tsume: own.tsume,
            ..first.clone()
        };
        let run = |(own, first): (&StyleRun<TextStyle>, &StyleRun<TextStyle>)| StyleRun {
            start: own.start,
            style: style(&own.style, &first.style),
        };
        TextDocument {
            text: first.text.clone(),
            line_orientation: first.line_orientation,
            style: style(&self.style, &first.style),
            runs: self.runs.iter().zip(&first.runs).map(run).collect(),
            ..self.clone()
        }
    }

    pub fn new(text: impl Into<String>, font: impl Into<String>, font_size: f64) -> Self {
        Self {
            text: text.into(),
            line_orientation: LineOrientation::Horizontal,
            style: TextStyle {
                font: font.into(),
                font_size,
                fill_color: white(),
                stroke_color: None,
                stroke_off_color: None,
                stroke_width: 0.,
                stroke_over_fill: false,
                tracking: 0.,
                leading: None,
                baseline_shift: 0.,
                vertical_scale: 100.,
                horizontal_scale: 100.,
                tsume: 0.,
                faux_bold: false,
                faux_italic: false,
                all_caps: false,
                small_caps: false,
                baseline_direction: BaselineDirection::Default,
                baseline_option: BaselineOption::Normal,
                ligatures: false,
                hindi_digits: false,
                no_break: false,
                line_join: TextJoin::Miter,
                auto_kern: AutoKern::Metrics,
                kerning: 0.,
                digit_set: DigitSet::Default,
                all_small_caps: false,
            },
            runs: vec![],
            paragraph: ParagraphStyle::default(),
            paragraphs: vec![],
            box_size: None,
            box_position: None,
            text_box: TextBox::default(),
            first_kerning: 0.,
            columns_left_to_right: false,
        }
    }

    pub fn style_at(&self, i: usize) -> &TextStyle {
        at(&self.style, &self.runs, i)
    }
    pub fn paragraph_at(&self, i: usize) -> &ParagraphStyle {
        at(&self.paragraph, &self.paragraphs, i)
    }

    pub fn edit_styles(&mut self, range: Range<usize>, f: impl FnMut(&mut TextStyle)) {
        edit(
            &mut self.style,
            &mut self.runs,
            self.text.chars().count(),
            range,
            f,
        );
    }

    /// Paragraph starts, including the empty paragraph after a trailing break.
    pub fn paragraph_starts(&self) -> Vec<usize> {
        let mut starts = vec![0];
        let mut chars = self.text.chars().enumerate().peekable();
        while let Some((i, c)) = chars.next() {
            if c == '\r' && chars.peek().is_some_and(|(_, c)| *c == '\n') {
                continue;
            }
            if matches!(c, '\n' | '\r') {
                starts.push(i + 1);
            }
        }
        starts
    }

    pub fn edit_paragraphs(&mut self, range: Range<usize>, f: impl FnMut(&mut ParagraphStyle)) {
        let starts = self.paragraph_starts();
        let start = starts[starts.partition_point(|i| *i <= range.start) - 1];
        let len = self.text.chars().count() + 1;
        let end = starts
            .iter()
            .copied()
            .find(|i| *i > start && *i >= range.end)
            .unwrap_or(len);
        edit(
            &mut self.paragraph,
            &mut self.paragraphs,
            len,
            start..end,
            f,
        );
    }

    /// Inserted text takes the replaced character's style, or the preceding
    /// character's style at a caret. Suffixes retain their original styles.
    pub fn replace_range(&mut self, range: Range<usize>, replacement: &str) {
        let len = self.text.chars().count();
        let a = range.start.min(len);
        let b = range.end.clamp(a, len);
        let byte = |i| {
            self.text
                .char_indices()
                .nth(i)
                .map_or(self.text.len(), |(b, _)| b)
        };
        let bytes = byte(a)..byte(b);
        if &self.text[bytes.clone()] == replacement {
            return;
        }
        let n = replacement.chars().count();
        let inherited = self
            .style_at(if a == b { a.saturating_sub(1) } else { a })
            .clone();
        let suffix = self.style_at(b).clone();
        self.runs.retain(|r| r.start < a || r.start > b);
        for r in &mut self.runs {
            if r.start > b {
                r.start = r.start - b + a + n;
            }
        }
        for (i, style, keep) in [(a, inherited, n > 0 || len == b), (a + n, suffix, b < len)] {
            if keep {
                if i == 0 {
                    self.style = style;
                } else {
                    let k = self.runs.partition_point(|r| r.start < i);
                    self.runs.insert(k, StyleRun { start: i, style });
                }
            }
        }
        let new_len = len - b + a + n;
        self.runs.retain(|r| r.start < new_len);
        merge(&self.style, &mut self.runs);
        self.text.replace_range(bytes, replacement);
        let old = std::mem::take(&mut self.paragraphs);
        for i in self.paragraph_starts().into_iter().skip(1) {
            let source = if i <= a {
                i
            } else if i <= a + n {
                a
            } else {
                i - a - n + b
            };
            let style = at(&self.paragraph, &old, source);
            if style != self.paragraph_at(i) {
                self.paragraphs.push(StyleRun {
                    start: i,
                    style: style.clone(),
                });
            }
        }
    }

    /// For controls which supply a whole string, retain the common prefix and suffix.
    pub fn set_text(&mut self, value: &str) {
        if self.text == value {
            return;
        }
        let prefix = self
            .text
            .chars()
            .zip(value.chars())
            .take_while(|(a, b)| a == b)
            .count();
        let old = self.text.chars().count();
        let new = value.chars().count();
        let suffix = self
            .text
            .chars()
            .rev()
            .zip(value.chars().rev())
            .take((old.min(new)) - prefix)
            .take_while(|(a, b)| a == b)
            .count();
        let byte = |i| value.char_indices().nth(i).map_or(value.len(), |(b, _)| b);
        self.replace_range(
            prefix..old - suffix,
            &value[byte(prefix)..byte(new - suffix)],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_split_shift_and_coalesce_unicode_styles() {
        let mut doc: TextDocument =
            serde_json::from_str(r#"{"text":"A中🙂B","font":"Arial","font_size":12}"#).unwrap();
        assert_eq!(doc.style_at(3), &doc.style);
        doc.edit_styles(1..3, |s| s.font_size = 24.);
        doc.replace_range(2..2, "xy");
        assert_eq!(doc.style_at(4).font_size, 24.);
        assert_eq!(doc.style_at(5).font_size, 12.);
        doc.replace_range(1..5, "");
        assert_eq!(doc.text, "AB");
        assert!(doc.runs.is_empty());
    }

    #[test]
    fn paragraph_splits_inherit_and_joins_keep_the_first_style() {
        let mut doc = TextDocument::new("one\r\ntwo\nthree", "Arial", 12.);
        doc.edit_paragraphs(5..7, |p| p.left_indent = 24.);
        doc.replace_range(6..6, "\n");
        assert_eq!(doc.paragraph_at(7).left_indent, 24.);
        doc.replace_range(3..5, "");
        assert_eq!(doc.paragraph_at(3).left_indent, 0.);
        assert_eq!(doc.paragraph_at(5).left_indent, 24.);
        assert_eq!(doc.paragraph_at(8).left_indent, 0.);
    }
}
