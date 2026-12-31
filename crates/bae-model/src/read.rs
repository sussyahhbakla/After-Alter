//! Reading JSON with little code.
//!
//! Read flattened text fields directly, sharing their field tables between
//! project and command deserializers. Keep serde's tagged reader for `Value`: when the
//! payload precedes the type, its buffer preserves duplicate keys for validation.

use std::fmt;
use std::marker::PhantomData;

use serde::de::{
    DeserializeSeed, Deserializer, EnumAccess, Error, IgnoredAny, MapAccess, SeqAccess,
    VariantAccess, Visitor,
};

/// A struct that is read field by field ([`fields!`]).
pub trait Fields: Sized {
    const NAME: &'static str;
    /// How many fields it has, with those of the structs that are written as if theirs were
    /// its own.
    const COUNT: usize;
    const OWN: &'static [&'static str];

    /// What it is when nothing is said.
    fn start() -> Self;
    /// Which field `key` is.
    fn find(key: &str) -> Option<usize>;
    fn name(at: usize) -> &'static str;
    /// The field has to be there.
    fn needed(at: usize) -> bool;
    fn read<'de, A: MapAccess<'de>>(&mut self, at: usize, map: &mut A) -> Result<(), A::Error>;
    fn positional<'de, A: SeqAccess<'de>>(seq: A) -> Result<Self, A::Error>;
}

/// Reads a struct; what it does not know is passed over.
pub fn read_fields<'de, T: Fields, D: Deserializer<'de>>(d: D) -> Result<T, D::Error> {
    struct Whole<T>(PhantomData<T>);
    impl<'de, T: Fields> Visitor<'de> for Whole<T> {
        type Value = T;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "struct {}", T::NAME)
        }
        fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<T, A::Error> {
            if T::COUNT != T::OWN.len() {
                return Err(A::Error::invalid_type(serde::de::Unexpected::Seq, &self));
            }
            T::positional(seq)
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<T, A::Error> {
            const { assert!(T::COUNT <= 64) };
            let (mut all, mut seen) = (T::start(), 0_u64);
            while let Some(found) = map.next_key_seed(Key(T::find))? {
                let Some(at) = found else {
                    map.next_value::<IgnoredAny>()?;
                    continue;
                };
                if seen & (1 << at) != 0 {
                    return Err(A::Error::duplicate_field(T::name(at)));
                }
                seen |= 1 << at;
                all.read(at, &mut map)?;
            }
            match (0..T::COUNT).find(|at| seen & (1 << at) == 0 && T::needed(*at)) {
                Some(at) => Err(A::Error::missing_field(T::name(at))),
                None => Ok(all),
            }
        }
    }
    // Serde accepts an array for a plain struct, but not a flattened one.
    if T::COUNT == T::OWN.len() {
        d.deserialize_struct(T::NAME, T::OWN, Whole(PhantomData))
    } else {
        d.deserialize_map(Whole(PhantomData))
    }
}

/// What a key is, without keeping it.
pub struct Key(pub fn(&str) -> Option<usize>);

impl<'de> DeserializeSeed<'de> for Key {
    type Value = Option<usize>;
    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<Option<usize>, D::Error> {
        d.deserialize_identifier(self)
    }
}

impl Visitor<'_> for Key {
    type Value = Option<usize>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("field identifier")
    }
    fn visit_str<E: Error>(self, key: &str) -> Result<Option<usize>, E> {
        Ok(self.0(key))
    }
}

/// Reads one of `tokens`: which.
pub fn read_token<'de, D: Deserializer<'de>>(
    d: D,
    name: &'static str,
    tokens: &'static [&'static str],
) -> Result<usize, D::Error> {
    struct Token(&'static str, &'static [&'static str]);
    impl<'de> DeserializeSeed<'de> for Token {
        type Value = usize;
        fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<usize, D::Error> {
            d.deserialize_identifier(self)
        }
    }
    impl<'de> Visitor<'de> for Token {
        type Value = usize;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "enum {}", self.0)
        }
        fn visit_str<E: Error>(self, token: &str) -> Result<usize, E> {
            let at = self.1.iter().position(|t| *t == token);
            at.ok_or_else(|| E::unknown_variant(token, self.1))
        }
        fn visit_enum<A: EnumAccess<'de>>(self, data: A) -> Result<usize, A::Error> {
            let (at, variant) = data.variant_seed(self)?;
            variant.unit_variant()?;
            Ok(at)
        }
    }
    d.deserialize_enum(name, tokens, Token(name, tokens))
}

/// `Deserialize` for a struct whose fields are named, as `#[derive(Deserialize)]` has it with
/// `#[serde(default)]` for all but those after `needs`; those of the structs after `within`
/// stand among its own, as with `#[serde(flatten)]`. (The compiler finds a name that is no
/// field; `every_field_is_read` the field that has no name here.)
macro_rules! fields {
    ($type:ident = $start:expr; $($field:ident)*; needs $($need:ident)*; within $($part:ident: $of:ty),*) => {
        impl $crate::read::Fields for $type {
            const NAME: &'static str = stringify!($type);
            const OWN: &'static [&'static str] = Self::NAMES;
            const COUNT: usize = $type::NAMES.len() $(+ <$of as $crate::read::Fields>::COUNT)*;

            fn start() -> Self {
                $start
            }

            fn find(key: &str) -> Option<usize> {
                #[allow(non_camel_case_types)]
                enum Index { $($field,)* }
                let own = match key {
                    $(stringify!($field) => Some(Index::$field as usize),)*
                    _ => None,
                };
                #[allow(unused_mut, unused_assignments)]
                let mut before = Self::NAMES.len();
                $(
                    let own = own.or_else(|| {
                        <$of as $crate::read::Fields>::find(key).map(|at| before + at)
                    });
                    before += <$of as $crate::read::Fields>::COUNT;
                )*
                let _ = before;
                own
            }

            #[allow(unused_mut)]
            fn name(mut at: usize) -> &'static str {
                if let Some(name) = Self::NAMES.get(at) {
                    return name;
                }
                at -= Self::NAMES.len();
                $(
                    if at < <$of as $crate::read::Fields>::COUNT {
                        return <$of as $crate::read::Fields>::name(at);
                    }
                    at -= <$of as $crate::read::Fields>::COUNT;
                )*
                unreachable!("field {at}")
            }

            #[allow(unused_mut)]
            fn needed(mut at: usize) -> bool {
                if let Some(name) = Self::NAMES.get(at) {
                    let needs: &[&str] = &[$(stringify!($need)),*];
                    return needs.contains(name);
                }
                at -= Self::NAMES.len();
                $(
                    if at < <$of as $crate::read::Fields>::COUNT {
                        return <$of as $crate::read::Fields>::needed(at);
                    }
                    at -= <$of as $crate::read::Fields>::COUNT;
                )*
                unreachable!("field {at}")
            }

            #[allow(unused_mut, unused_assignments)]
            fn read<'de, A: serde::de::MapAccess<'de>>(
                &mut self,
                mut at: usize,
                map: &mut A,
            ) -> Result<(), A::Error> {
                $(
                    if at == 0 {
                        self.$field = map.next_value()?;
                        return Ok(());
                    }
                    at -= 1;
                )*
                $(
                    if at < <$of as $crate::read::Fields>::COUNT {
                        return $crate::read::Fields::read(&mut self.$part, at, map);
                    }
                    at -= <$of as $crate::read::Fields>::COUNT;
                )*
                unreachable!("field {at}")
            }

            fn positional<'de, A: serde::de::SeqAccess<'de>>(mut seq: A) -> Result<Self, A::Error> {
                let mut value = Self::start();
                // Required fields, if any, precede the optional ones.
                let mut read = 0;
                $(
                    let Some(field) = seq.next_element()? else {
                        if Self::needed(read) {
                            return Err(serde::de::Error::missing_field(Self::NAMES[read]));
                        }
                        return Ok(value);
                    };
                    value.$field = field;
                    read += 1;
                )*
                debug_assert_eq!(read, Self::NAMES.len());
                Ok(value)
            }
        }

        impl $type {
            const NAMES: &'static [&'static str] = &[$(stringify!($field)),*];
        }

        impl<'de> serde::Deserialize<'de> for $type {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                $crate::read::read_fields(d)
            }
        }
    };
}
pub(crate) use fields;

/// `Deserialize` for an enum that is one of some tokens, as serde writes it.
macro_rules! tokens {
    ($type:ident: $($variant:ident = $token:literal),* $(,)?) => {
        impl<'de> serde::Deserialize<'de> for $type {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                const ALL: &[$type] = &[$($type::$variant),*];
                Ok(ALL[$crate::read::read_token(d, stringify!($type), &[$($token),*])?])
            }
        }

        #[cfg(test)]
        impl $crate::read::tests::Tokens for $type {
            const ALL: &'static [Self] = &[$($type::$variant),*];
        }
    };
}
pub(crate) use tokens;

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeSet;
    use std::fmt::Debug;

    use schemars::JsonSchema;
    use serde::{Serialize, de::DeserializeOwned};
    use serde_json::{Value as Json, from_str, from_value, json, to_value};

    use super::Fields;
    use crate::*;

    /// All there are of an enum read by [`tokens!`](super::tokens).
    pub trait Tokens: Sized + 'static {
        const ALL: &'static [Self];
    }

    /// The names of `T`'s fields where its schema has them.
    fn every_field_of<T: Fields + JsonSchema>() {
        if T::COUNT == T::OWN.len() {
            assert!((0..T::COUNT).map(T::needed).rev().is_sorted());
        }
        let schema = schemars::SchemaGenerator::default().into_root_schema_for::<T>();
        let said = schema.get("properties").unwrap().as_object().unwrap();
        let said: BTreeSet<&str> = said.keys().map(String::as_str).collect();
        let read: BTreeSet<&str> = (0..T::COUNT).map(T::name).collect();
        assert_eq!(read, said, "{}", T::NAME);
        for (at, name) in (0..T::COUNT).map(|at| (at, T::name(at))) {
            assert_eq!(T::find(name), Some(at), "{name}");
        }
        assert_eq!(T::find("no such field"), None);
        let needed: BTreeSet<&str> = (0..T::COUNT)
            .filter(|at| T::needed(*at))
            .map(T::name)
            .collect();
        let required = schema.get("required").and_then(Json::as_array);
        let required = required
            .into_iter()
            .flatten()
            .map(|name| name.as_str().unwrap());
        assert_eq!(needed, required.collect::<BTreeSet<&str>>(), "{}", T::NAME);
    }

    #[test]
    fn every_field_is_read() {
        every_field_of::<TextBox>();
        every_field_of::<TextStyle>();
        every_field_of::<ParagraphStyle>();
        every_field_of::<TextDocument>();
    }

    fn every_token_of<T: Tokens + Serialize + DeserializeOwned + JsonSchema + PartialEq + Debug>() {
        fn strings(schema: &Json, out: &mut BTreeSet<String>) {
            match schema {
                Json::Object(all) => {
                    for (key, what) in all {
                        match (key.as_str(), what) {
                            ("const", Json::String(one)) => {
                                out.insert(one.clone());
                            }
                            ("enum", Json::Array(some)) => {
                                out.extend(some.iter().map(|s| s.as_str().unwrap().to_owned()));
                            }
                            ("title" | "description" | "$schema", _) => {}
                            _ => strings(what, out),
                        }
                    }
                }
                Json::Array(all) => all.iter().for_each(|one| strings(one, out)),
                _ => {}
            }
        }
        let schema = schemars::SchemaGenerator::default().into_root_schema_for::<T>();
        let mut said = BTreeSet::new();
        strings(schema.as_value(), &mut said);
        let mut read = BTreeSet::new();
        for one in T::ALL {
            let token = to_value(one).unwrap();
            assert_eq!(from_value::<T>(token.clone()).unwrap(), *one);
            assert_eq!(from_str::<T>(&token.to_string()).unwrap(), *one);
            read.insert(token.as_str().unwrap().to_owned());
        }
        assert_eq!(read, said);
        for not in [json!("no such token"), json!(1), json!(null), json!(["a"])] {
            assert!(from_value::<T>(not.clone()).is_err(), "{not}");
            assert!(from_str::<T>(&not.to_string()).is_err(), "{not}");
        }
    }

    #[test]
    fn every_token_is_read() {
        every_token_of::<BaselineOption>();
        every_token_of::<LineOrientation>();
        every_token_of::<BaselineDirection>();
        every_token_of::<TextJoin>();
        every_token_of::<AutoKern>();
        every_token_of::<DigitSet>();
        every_token_of::<BoxAlign>();
        every_token_of::<FirstBaseline>();
        every_token_of::<ValueType>();
    }

    /// From text and from a value alike.
    fn read<T: DeserializeOwned + PartialEq + Debug>(json: &str) -> Result<T, String> {
        let text = from_str::<T>(json).map_err(|e| e.to_string());
        if let Ok(value) = from_str::<Json>(json)
            && !json.contains("twice")
        {
            let value = from_value::<T>(value).map_err(|e| e.to_string());
            match (&text, &value) {
                (Ok(a), Ok(b)) => assert_eq!(a, b),
                (Err(_), Err(_)) => {}
                _ => panic!("{json}: {text:?} but {value:?}"),
            }
        }
        text
    }

    #[test]
    fn positional_fields_and_duplicate_payload_keys_follow_serde() {
        assert_eq!(read::<TextBox>("[]").unwrap(), TextBox::default());
        assert_eq!(
            read::<ParagraphStyle>("[]").unwrap(),
            ParagraphStyle::default()
        );
        assert_eq!(read::<PrimSpec>("[]").unwrap(), PrimSpec::default());
        assert!(read::<TextStyle>(r#"["A"]"#).is_err());
        let style = read::<TextStyle>(r#"["A",72]"#).unwrap();
        assert_eq!(
            style,
            read::<TextStyle>(r#"{"font":"A","font_size":72}"#).unwrap()
        );
        assert!(read::<PrimTree>(r#"["a"]"#).is_err());
        assert_eq!(
            read::<TextJoin>(r#"{"bevel":null}"#).unwrap(),
            TextJoin::Bevel
        );
        assert_eq!(
            read::<Value>(r#"["float",1.5]"#).unwrap(),
            Value::Float(1.5)
        );
        assert!(
            from_str::<Value>(r#"{"value":{"den":1,"den":1,"num":30},"type":"frame_rate"}"#)
                .is_err()
        );
    }

    #[test]
    fn a_text_is_read_as_it_was_written() {
        // The least there is.
        let least = r#"{"text":"Hi","font":"ArialMT","font_size":72}"#;
        let text: TextDocument = read(least).unwrap();
        assert_eq!(
            (text.style.font_size, text.style.fill_color),
            (72.0, [1.0; 4])
        );
        assert_eq!(
            (text.style.vertical_scale, text.style.horizontal_scale),
            (100.0, 100.0)
        );
        assert_eq!(text.paragraph, ParagraphStyle::default());
        // What a later version adds is passed over, whatever it is.
        let later = r#"{"new":{"a":[1,{"b":null}]},"text":"Hi","font":"ArialMT","font_size":72}"#;
        assert_eq!(read::<TextDocument>(later).unwrap(), text);
        for (json, said) in [
            (r#"{"font":"A","font_size":72}"#, "missing field `text`"),
            (r#"{"text":"Hi","font_size":72}"#, "missing field `font`"),
            (r#"{"text":"Hi","font":"A"}"#, "missing field `font_size`"),
            (
                r#"{"text":"Hi","font":"A","font_size":"72"}"#,
                "invalid type: string",
            ),
            (
                r#"{"text":"Hi","font":"A","font_size":null}"#,
                "invalid type: null",
            ),
            (
                r#"{"text":"twice","text":"Hi","font":"A","font_size":1}"#,
                "duplicate field `text`",
            ),
            (
                r#"{"text":"Hi","font":"A","font_size":1,"line_join":"x"}"#,
                "unknown variant `x`",
            ),
            (
                r#"{"text":"Hi","font":"A","font_size":1,"fill_color":[1,2]}"#,
                "invalid length 2",
            ),
            (r#"{"text":"Hi","font":"A","font_size":1"#, "EOF"),
            ("[]", "expected struct TextDocument"),
            ("7", "expected struct TextDocument"),
        ] {
            let error = read::<TextDocument>(json).unwrap_err();
            assert!(error.contains(said), "{json}: {error}");
        }
    }

    #[test]
    fn a_value_may_come_before_its_type() {
        let text = to_value(TextDocument::new("Hi", "ArialMT", 72.0)).unwrap();
        let kinds = [
            ("float", json!(1.5)),
            ("float", json!(2)),
            ("int", json!(-3)),
            ("bool", json!(true)),
            ("string", json!("a")),
            ("vec2", json!([1.0, 2.0])),
            ("vec3", json!([1.0, 2.0, 3.0])),
            ("color", json!([0.0, 0.5, 1.0, 1.0])),
            (
                "bezier",
                json!({"vertices": [[0.0, 0.0]], "in_tangents": [[0.0, 0.0]], "out_tangents": [[0.0, 0.0]], "closed": true}),
            ),
            ("enum", json!("normal")),
            ("asset_ref", json!("/a")),
            ("prim_ref", json!("/a/b")),
            ("bytes", json!("AQID")),
            ("float_list", json!([1.0, 2.5])),
            ("time", json!(705_600_000)),
            ("frame_rate", json!({"num": 30000, "den": 1001})),
            ("text_document", text),
        ];
        let all: BTreeSet<_> = kinds.iter().map(|(kind, _)| *kind).collect();
        assert_eq!(all.len(), <ValueType as Tokens>::ALL.len());
        for (kind, value) in kinds {
            let first = format!(r#"{{"type":"{kind}","value":{value}}}"#);
            let last = format!(r#"{{"value":{value},"type":"{kind}"}}"#);
            let one = read::<Value>(&first).unwrap_or_else(|e| panic!("{first}: {e}"));
            assert_eq!(read::<Value>(&last).unwrap(), one, "{last}");
            assert_eq!(
                read::<Value>(&serde_json::to_string(&one).unwrap()).unwrap(),
                one
            );
            // With something beside them, and with what is of another type.
            let more = format!(r#"{{"by":[1],"value":{value},"at":{{}},"type":"{kind}"}}"#);
            assert_eq!(read::<Value>(&more).unwrap(), one, "{more}");
            for not in [
                format!(r#"{{"type":"{kind}"}}"#),
                format!(r#"{{"type":"{kind}","value":{{"not":1}}}}"#),
                format!(r#"{{"value":{{"not":1}},"type":"{kind}"}}"#),
                format!(r#"{{"value":{value}}}"#),
                format!(r#"{{"type":"twice","type":"{kind}","value":{value}}}"#),
                format!(r#"{{"type":"{kind}","value":{value},"value":{value},"twice":0}}"#),
                format!(r#"{{"type":"{kind}s","value":{value}}}"#),
                first[..first.len() - 1].to_owned(),
            ] {
                assert!(read::<Value>(&not).is_err(), "{not}");
            }
        }
    }

    #[test]
    fn flattened_prim_values_keep_their_numeric_variant_tags() {
        // Serde's flatten buffer accepts the variant index here. Reading the
        // attribute directly from JSON would reject these old inputs.
        let json =
            r#"{"name":"a","attrs":{"x":{"value":[1,2],"keyframes":{"0":{"value":[1,2]}}}}}"#;
        let tree = read::<PrimTree>(json).unwrap();
        let attribute = tree.spec.attrs.get("x").unwrap();
        assert_eq!(attribute.value, Some(Value::Int(2)));
        assert_eq!(attribute.keyframes[&Time::ZERO].value, Value::Int(2));
    }

    #[test]
    fn a_tree_is_read_with_all_below_it() {
        let tree = r#"{"name":"a","prim_type":"layer","specifier":"def","attrs":{"x":{"value":{"type":"float","value":1.0},"keyframes":{"0":{"value":{"type":"float","value":2.0}},"705600000":{"value":{"type":"float","value":3.0}}}}},"children":[{"name":"b","references":[]}]}"#;
        let tree: PrimTree = read(tree).unwrap();
        assert_eq!((tree.len(), tree.children[0].name.as_str()), (2, "b"));
        assert_eq!(tree.spec.attrs.len(), 1);
        assert_eq!(
            read::<PrimTree>(&serde_json::to_string(&tree).unwrap()).unwrap(),
            tree
        );
        assert!(
            read::<PrimTree>(r#"{"specifier":"def"}"#)
                .unwrap_err()
                .contains("missing field `name`")
        );
    }
}
