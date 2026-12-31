//! Attribute values.

use std::hash::{Hash, Hasher};
use std::sync::{Arc, OnceLock};

use crate::TextDocument;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::path::PrimPath;
use crate::read::tokens;
use crate::time::{FrameRate, Time};

/// A value stored in an attribute or keyframe.
///
/// Serialized as `{"type": "<kind>", "value": ...}` so that JSON exported for agents
/// and diffs is self-describing (an `Int` never turns into a `Float`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Value {
    Float(f64),
    Int(i64),
    Bool(bool),
    String(String),
    Vec2([f64; 2]),
    Vec3([f64; 3]),
    /// Linear-light or display-referred RGBA, depending on the attribute; values may
    /// exceed 0..1 (32-bit float projects).
    Color([f64; 4]),
    /// A Bezier path (AE shape path / mask path, Ai path). Whoever has the same one shares it.
    Bezier(Arc<BezierPath>),
    /// A token from a fixed set (blend mode, layer kind, popup menu entry …).
    Enum(String),
    /// Reference to an `Asset` prim.
    AssetRef(PrimPath),
    /// Reference to any prim (parent layer, track matte, layer parameter …).
    PrimRef(PrimPath),
    /// Opaque binary data (AE "arbitrary data" parameters, plugin state). Base64 in JSON.
    /// Whoever has the same one shares it.
    Bytes(#[schemars(with = "String")] Bytes),
    /// A list of numbers (dash pattern, gradient stops encoded flat, …).
    FloatList(Vec<f64>),
    /// A point in time or a duration (in/out points, start time, marker duration).
    Time(Time),
    /// A frame rate (comps, footage interpretation).
    FrameRate(FrameRate),
    /// A text layer's source text: one whole document per keyframe, as in AE.
    TextDocument(Box<TextDocument>),
}

/// The type of a [`Value`], used for schemas and validation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ValueType {
    Float,
    Int,
    Bool,
    String,
    Vec2,
    Vec3,
    Color,
    Bezier,
    Enum,
    AssetRef,
    PrimRef,
    Bytes,
    FloatList,
    Time,
    FrameRate,
    TextDocument,
}

tokens!(ValueType:
    Float = "float",
    Int = "int",
    Bool = "bool",
    String = "string",
    Vec2 = "vec2",
    Vec3 = "vec3",
    Color = "color",
    Bezier = "bezier",
    Enum = "enum",
    AssetRef = "asset_ref",
    PrimRef = "prim_ref",
    Bytes = "bytes",
    FloatList = "float_list",
    Time = "time",
    FrameRate = "frame_rate",
    TextDocument = "text_document",
);

impl Value {
    /// Scales a point or path: x by the first factor, y and z by the second
    /// (to a billionth, so that 150 of 300 is 250 of 500). Other values stay.
    pub fn scale_points(&mut self, [sx, sy]: [f64; 2]) {
        let scale = |v: &mut f64, by: f64| *v = (*v * by * 1e9).round() / 1e9;
        match self {
            Value::Vec2([x, y]) => {
                scale(x, sx);
                scale(y, sy);
            }
            Value::Vec3([x, y, z]) => {
                scale(x, sx);
                scale(y, sy);
                scale(z, sy);
            }
            Value::Bezier(path) => {
                let path = Arc::make_mut(path);
                for [x, y] in path
                    .vertices
                    .iter_mut()
                    .chain(&mut path.in_tangents)
                    .chain(&mut path.out_tangents)
                {
                    scale(x, sx);
                    scale(y, sy);
                }
            }
            _ => {}
        }
    }

    pub fn value_type(&self) -> ValueType {
        match self {
            Value::Float(_) => ValueType::Float,
            Value::Int(_) => ValueType::Int,
            Value::Bool(_) => ValueType::Bool,
            Value::String(_) => ValueType::String,
            Value::Vec2(_) => ValueType::Vec2,
            Value::Vec3(_) => ValueType::Vec3,
            Value::Color(_) => ValueType::Color,
            Value::Bezier(_) => ValueType::Bezier,
            Value::Enum(_) => ValueType::Enum,
            Value::AssetRef(_) => ValueType::AssetRef,
            Value::PrimRef(_) => ValueType::PrimRef,
            Value::Bytes(_) => ValueType::Bytes,
            Value::FloatList(_) => ValueType::FloatList,
            Value::Time(_) => ValueType::Time,
            Value::FrameRate(_) => ValueType::FrameRate,
            Value::TextDocument(_) => ValueType::TextDocument,
        }
    }

    pub fn as_time(&self) -> Option<Time> {
        match *self {
            Value::Time(t) => Some(t),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match *self {
            Value::Float(v) => Some(v),
            Value::Int(v) => Some(v as f64),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match *self {
            Value::Bool(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) | Value::Enum(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_prim_ref(&self) -> Option<&PrimPath> {
        match self {
            Value::PrimRef(p) | Value::AssetRef(p) => Some(p),
            _ => None,
        }
    }

    /// Number of animatable scalar dimensions (AE keyframe ease has one entry per dimension
    /// for non-spatial properties).
    pub fn dimensions(&self) -> usize {
        match self {
            Value::Float(_) | Value::Int(_) | Value::Bool(_) => 1,
            Value::Vec2(_) => 2,
            Value::Vec3(_) => 3,
            Value::Color(_) => 4,
            Value::FloatList(v) => v.len(),
            _ => 1,
        }
    }
}

impl From<f64> for Value {
    fn from(v: f64) -> Self {
        Value::Float(v)
    }
}
impl From<i64> for Value {
    fn from(v: i64) -> Self {
        Value::Int(v)
    }
}
impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Value::Bool(v)
    }
}
impl From<&str> for Value {
    fn from(v: &str) -> Self {
        Value::String(v.to_owned())
    }
}
impl From<String> for Value {
    fn from(v: String) -> Self {
        Value::String(v)
    }
}
impl From<[f64; 2]> for Value {
    fn from(v: [f64; 2]) -> Self {
        Value::Vec2(v)
    }
}
impl From<[f64; 3]> for Value {
    fn from(v: [f64; 3]) -> Self {
        Value::Vec3(v)
    }
}

/// The data of a [`Value::Bytes`]. A frame hands its parameters on several times and asks
/// each time whether they are still the same: that copies nothing, and reads all of it only
/// once.
#[derive(Clone, Default)]
pub struct Bytes(Arc<Kept>);

#[derive(Default)]
struct Kept {
    data: Vec<u8>,
    /// [`Bytes::digest`], once it was asked for.
    digest: OnceLock<u64>,
}

impl Bytes {
    /// A number that is another one for other data. (Not to be stored: another version of
    /// BAE may have another one.)
    pub fn digest(&self) -> u64 {
        *self.0.digest.get_or_init(|| {
            let mut h = std::hash::DefaultHasher::new();
            self.0.data.hash(&mut h);
            h.finish()
        })
    }

    /// The data itself, copied only if somebody else has it too.
    pub fn into_vec(self) -> Vec<u8> {
        Arc::try_unwrap(self.0).map_or_else(|shared| shared.data.clone(), |own| own.data)
    }
}

impl std::ops::Deref for Bytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.0.data
    }
}

impl From<Vec<u8>> for Bytes {
    fn from(data: Vec<u8>) -> Self {
        Bytes(Arc::new(Kept {
            data,
            digest: OnceLock::new(),
        }))
    }
}

impl PartialEq for Bytes {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.0.data == other.0.data
    }
}

impl Hash for Bytes {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.digest().hash(h);
    }
}

impl std::fmt::Debug for Bytes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.data.fmt(f)
    }
}

impl Serialize for Bytes {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        base64_bytes::serialize(self, s)
    }
}

impl<'de> Deserialize<'de> for Bytes {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        base64_bytes::deserialize(d).map(Bytes::from)
    }
}

/// `v` as a coordinate that can be drawn. In a damaged project, or out of an
/// expression, one can be infinite or 1e200, and cutting a curve of that
/// length into lines takes more memory than there is.
pub fn drawable(v: f64) -> f64 {
    const FARTHEST: f64 = 1e7;
    if v.is_nan() {
        0.0
    } else {
        v.clamp(-FARTHEST, FARTHEST)
    }
}

/// A cubic Bezier path in AE's vertex + tangent form. Tangents are relative to their
/// vertex, as in AE `Shape.inTangents` / `outTangents`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BezierPath {
    pub vertices: Vec<[f64; 2]>,
    pub in_tangents: Vec<[f64; 2]>,
    pub out_tangents: Vec<[f64; 2]>,
    pub closed: bool,
    /// Mask feather points (AE variable-width mask feather); empty when unused.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feather: Vec<FeatherPoint>,
}

/// One variable mask feather point (AE `MaskFeatherPoint` fields).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FeatherPoint {
    /// Path segment the point sits on (0-based).
    pub segment: u32,
    /// Position within the segment, 0..1.
    pub t: f64,
    /// Feather radius in pixels.
    pub radius: f64,
    /// Tension, 0..1.
    #[serde(default)]
    pub tension: f64,
    /// Hold interpolation to the next point instead of smooth.
    #[serde(default)]
    pub hold: bool,
    /// Inner feather (true) or outer (false).
    #[serde(default)]
    pub inner: bool,
    /// Relative corner angle in degrees.
    #[serde(default)]
    pub corner_angle: f64,
}

impl BezierPath {
    /// Whether vertex and tangent arrays agree in length.
    pub fn is_consistent(&self) -> bool {
        self.vertices.len() == self.in_tangents.len()
            && self.vertices.len() == self.out_tangents.len()
    }

    /// Whether `segment` goes from one vertex to the next without handles.
    pub fn is_straight(&self, segment: usize) -> bool {
        let next = (segment + 1) % self.vertices.len().max(1);
        self.out_tangents.get(segment) == Some(&[0.0; 2])
            && self.in_tangents.get(next) == Some(&[0.0; 2])
    }

    /// Which part of the way along its segment a feather point at `t` is: what After Effects
    /// keeps of it. (Measured on straight and on curved segments, AE 26.2.1.)
    pub fn part_of_segment(&self, segment: u32, t: f64) -> f64 {
        let part = match self.is_straight(segment as usize) {
            true => t * t * (3.0 - 2.0 * t),
            false => (SegmentLength::new(self, segment as usize))
                .map_or(t, |length| length.part(t.clamp(0.0, 1.0))),
        };
        // (Rounded: there and back it is what it was.)
        (part * 1e12).round() / 1e12
    }

    /// The `t` of a feather point that is `part` of the way along its segment.
    pub fn t_at_part(&self, segment: u32, part: f64) -> f64 {
        match self.is_straight(segment as usize) {
            true => 0.5 - ((1.0 - 2.0 * part.clamp(0.0, 1.0)).asin() / 3.0).sin(),
            false if part <= 0.0 || part >= 1.0 => part.clamp(0.0, 1.0),
            false => SegmentLength::new(self, segment as usize).map_or(part, |l| l.t(part)),
        }
    }
}

/// How long a segment of a path is up to a point of it.
struct SegmentLength {
    /// From each of its control points to the next, across and down.
    sides: [[f64; 3]; 2],
    /// Up to the end of each of its [`Self::PIECES`] pieces, all of the same share of `t`.
    ends: [f64; Self::PIECES + 1],
}

impl SegmentLength {
    const PIECES: usize = 32;

    /// None for a segment that is not there, or has no length.
    fn new(path: &BezierPath, segment: usize) -> Option<Self> {
        let next = (segment + 1) % path.vertices.len().max(1);
        let (from, to) = (path.vertices.get(segment)?, path.vertices.get(next)?);
        let (out, into) = (path.out_tangents.get(segment)?, path.in_tangents.get(next)?);
        let sides = [0, 1].map(|d| [out[d], to[d] + into[d] - from[d] - out[d], -into[d]]);
        let mut length = Self {
            sides,
            ends: [0.0; Self::PIECES + 1],
        };
        for k in 0..Self::PIECES {
            length.ends[k + 1] =
                length.ends[k] + length.between(Self::start(k), Self::start(k + 1));
        }
        (length.ends[Self::PIECES] > 1e-9).then_some(length)
    }

    fn start(piece: usize) -> f64 {
        piece as f64 / Self::PIECES as f64
    }

    /// Its length from `a` to `b`, not far from each other (Gauss, three points).
    fn between(&self, a: f64, b: f64) -> f64 {
        let speed = |t: f64| {
            let c = 1.0 - t;
            let along = self
                .sides
                .map(|[p, q, r]| c * c * p + 2.0 * c * t * q + t * t * r);
            3.0 * along[0].hypot(along[1])
        };
        let (middle, half) = (0.5 * (a + b), 0.5 * (b - a));
        let beside = half * 0.6_f64.sqrt();
        half * (5.0 * (speed(middle - beside) + speed(middle + beside)) + 8.0 * speed(middle)) / 9.0
    }

    fn part(&self, t: f64) -> f64 {
        let piece = ((t * Self::PIECES as f64) as usize).min(Self::PIECES - 1);
        (self.ends[piece] + self.between(Self::start(piece), t)) / self.ends[Self::PIECES]
    }

    fn t(&self, part: f64) -> f64 {
        let way = part * self.ends[Self::PIECES];
        let piece = self.ends[1..Self::PIECES].partition_point(|end| *end <= way);
        let from = Self::start(piece);
        let (mut low, mut high) = (from, Self::start(piece + 1));
        for _ in 0..48 {
            let t = 0.5 * (low + high);
            if self.ends[piece] + self.between(from, t) < way {
                low = t;
            } else {
                high = t;
            }
        }
        0.5 * (low + high)
    }
}

pub mod base64_bytes {
    //! Minimal standard base64 (RFC 4648, padded) so `Bytes` values stay readable in JSON
    //! without another dependency.
    use serde::{Deserialize, Deserializer, Serializer};

    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    /// The value of each character, 64 for the others.
    const VALUES: [u8; 256] = {
        let mut values = [64; 256];
        let mut i = 0;
        while i < 64 {
            values[ALPHABET[i] as usize] = i as u8;
            i += 1;
        }
        values
    };

    pub fn encode(data: &[u8]) -> String {
        let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
        for chunk in data.chunks(3) {
            let b = [
                chunk[0],
                *chunk.get(1).unwrap_or(&0),
                *chunk.get(2).unwrap_or(&0),
            ];
            let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(ALPHABET[((n >> (18 - 6 * i)) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    pub fn decode(s: &str) -> Result<Vec<u8>, &'static str> {
        let s = s.trim_end_matches('=');
        let mut out = Vec::with_capacity(s.len() * 3 / 4);
        let mut acc = 0u32;
        let mut bits = 0;
        for c in s.bytes() {
            let v = VALUES[usize::from(c)];
            if v == 64 {
                return Err("invalid base64");
            }
            acc = (acc << 6) | u32::from(v);
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                out.push((acc >> bits) as u8);
            }
        }
        Ok(out)
    }

    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&encode(v))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let s = std::borrow::Cow::<str>::deserialize(d)?;
        decode(&s).map_err(serde::de::Error::custom)
    }

    #[cfg(test)]
    #[test]
    fn roundtrip() {
        for data in [
            &b""[..],
            b"f",
            b"fo",
            b"foo",
            b"foob",
            b"fooba",
            b"foobar",
            &[0, 255, 128, 7],
        ] {
            assert_eq!(decode(&encode(data)).unwrap(), data);
        }
        assert_eq!(encode(b"foobar"), "Zm9vYmFy");
        assert_eq!(encode(b"fo"), "Zm8=");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AE 26.2.1 drew this side with a point of 100 at 0.3, 0.5 and 0.7 of it: the feather was
    /// widest at `t` 0.40, 0.63 and 0.80.
    #[test]
    fn a_feather_point_is_so_far_along_its_side() {
        let side = |out, into| BezierPath {
            vertices: vec![[200.0, 700.0], [1800.0, 700.0]],
            out_tangents: vec![out, [0.0; 2]],
            in_tangents: vec![[0.0; 2], into],
            closed: true,
            ..Default::default()
        };
        let curved = side([40.0, -650.0], [-900.0, -500.0]);
        for (part, t) in [
            (0.0, 0.0),
            (0.3, 0.402),
            (0.5, 0.625),
            (0.7, 0.794),
            (1.0, 1.0),
        ] {
            assert!((curved.t_at_part(0, part) - t).abs() < 1e-3, "{part}");
        }
        // There and back it is what it was: also from an end without a handle, on a straight
        // side, and where there is nothing to go along.
        let paths = [
            curved,
            side([0.0; 2], [-900.0, -500.0]),
            side([0.0; 2], [0.0; 2]),
        ];
        for path in &paths {
            for k in 0..=20 {
                let part = f64::from(k) / 20.0;
                assert_eq!(path.part_of_segment(0, path.t_at_part(0, part)), part);
            }
        }
        assert_eq!(BezierPath::default().t_at_part(3, 0.25), 0.25);
        assert_eq!(BezierPath::default().part_of_segment(3, 0.25), 0.25);
    }

    #[test]
    fn tagged_json() {
        let v = Value::Vec2([1.0, 2.5]);
        let json = serde_json::to_string(&v).unwrap();
        assert_eq!(json, r#"{"type":"vec2","value":[1.0,2.5]}"#);
        assert_eq!(serde_json::from_str::<Value>(&json).unwrap(), v);
        // Int stays Int.
        let i: Value = serde_json::from_str(r#"{"type":"int","value":3}"#).unwrap();
        assert_eq!(i, Value::Int(3));
        let t = Value::Time(Time(705_600_000));
        assert_eq!(
            serde_json::to_string(&t).unwrap(),
            r#"{"type":"time","value":705600000}"#
        );
        let r = Value::FrameRate(FrameRate::FPS_29_97);
        assert_eq!(
            serde_json::to_string(&r).unwrap(),
            r#"{"type":"frame_rate","value":{"num":30000,"den":1001}}"#
        );
        let doc = Value::TextDocument(Box::new(TextDocument::new("Hi", "ArialMT", 72.0)));
        let json = serde_json::to_string(&doc).unwrap();
        assert_eq!(serde_json::from_str::<Value>(&json).unwrap(), doc);
        let b = Value::Bytes(vec![1, 2, 3].into());
        let json = serde_json::to_string(&b).unwrap();
        assert_eq!(json, r#"{"type":"bytes","value":"AQID"}"#);
        assert_eq!(serde_json::from_str::<Value>(&json).unwrap(), b);
    }

    /// Handing bytes on copies nothing; the same ones made apart are still the same.
    #[test]
    fn bytes_are_shared() {
        let hash = |b: &Bytes| {
            let mut h = std::hash::DefaultHasher::new();
            b.hash(&mut h);
            h.finish()
        };
        let one = Bytes::from(vec![1, 2, 3]);
        let copy = one.clone();
        assert_eq!(copy.as_ptr(), one.as_ptr());
        let apart = Bytes::from(vec![1, 2, 3]);
        assert_eq!((&one, hash(&one)), (&apart, hash(&apart)));
        let other = Bytes::from(vec![1, 2, 4]);
        assert!(one != other && hash(&one) != hash(&other));
        let at = one.as_ptr();
        drop(copy);
        let alone = one.into_vec();
        assert_eq!(alone.as_ptr(), at);
    }
}
