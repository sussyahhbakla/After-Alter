//! Static Rust effects from definitions.tsv, indexed by build.rs in the package archive.
//! Parse decimal values directly into f64 so even captured non-integer defaults round-trip.
use super::{DefBuilder, ParamKind, Value};

impl DefBuilder {
    pub(crate) fn stored(match_name: &str) -> Self {
        let mut lines = crate::packed::text(match_name).lines();
        let (name, category) = lines.next().unwrap().split_once('\t').unwrap();
        let mut builder = Self::new(match_name, name, category);
        for line in lines {
            builder.push_row(line);
        }
        builder
    }

    pub(crate) fn push_row(&mut self, line: &str) {
        let mut columns = line.split('\t');
        let [id, en, zh, kind, value, identity, flags] =
            std::array::from_fn(|_| columns.next().unwrap());
        self.push(id.parse().unwrap(), en, zh, control(kind), default(value));
        let param = self.last();
        match identity {
            "+" => (),
            "-" => param.match_name = None,
            other => param.match_name = Some(other.to_owned()),
        }
        if flags != "-" {
            param.flags = serde_json::from_str(flags).unwrap();
        }
    }
}

fn control(text: &str) -> ParamKind {
    let (kind, args) = text.split_once(' ').unwrap_or((text, ""));
    match kind {
        "slider" => {
            let mut parts = args.split(' ');
            let mut next = || parts.next().unwrap();
            ParamKind::Slider {
                valid_min: next().parse().unwrap(),
                valid_max: next().parse().unwrap(),
                slider_min: next().parse().unwrap(),
                slider_max: next().parse().unwrap(),
                precision: next().parse().unwrap(),
                integer: next().parse().unwrap(),
                display: next().to_owned(),
            }
        }
        "popup" => ParamKind::Popup {
            options: args.split('|').map(str::to_owned).collect(),
        },
        "angle" => ParamKind::Angle,
        "checkbox" => ParamKind::Checkbox,
        "color" => ParamKind::Color,
        "point" => ParamKind::Point,
        "layer" => ParamKind::Layer,
        "group_start" => ParamKind::GroupStart,
        "group_end" => ParamKind::GroupEnd,
        "curve_points" => ParamKind::CurvePoints,
        "arbitrary_data" => ParamKind::ArbitraryData,
        "path" => ParamKind::Path,
        "button" => ParamKind::Button,
        "display" => ParamKind::Display,
        _ => panic!("unknown control {text}"),
    }
}

fn default(text: &str) -> Option<Value> {
    let (kind, args) = text.split_once(' ').unwrap_or((text, ""));
    let mut numbers = args
        .split_ascii_whitespace()
        .map(|n| n.parse::<f64>().unwrap());
    Some(match kind {
        "-" => return None,
        "float" => Value::Float(args.parse().unwrap()),
        "int" => Value::Int(args.parse().unwrap()),
        "bool" => Value::Bool(args.parse().unwrap()),
        "bytes" if args.is_empty() => Value::Bytes(Vec::new().into()),
        "vec2" => Value::Vec2(std::array::from_fn(|_| numbers.next().unwrap())),
        "color" => Value::Color(std::array::from_fn(|_| numbers.next().unwrap())),
        "float_list" => Value::FloatList(numbers.collect()),
        _ => panic!("unknown parameter default {text}"),
    })
}

#[test]
fn each_packed_definition_supplies_the_registered_controls_in_order() {
    let rows = include_str!("../../definitions.tsv").lines();
    for header in rows.filter_map(|row| row.strip_prefix('@')) {
        let name = header.split_once('\t').unwrap().0;
        let (def, labels) = DefBuilder::stored(name).build();
        let registered = crate::get(name).unwrap().def();
        assert_eq!(def.params.len(), registered.params.len(), "{name}");
        for (param, actual) in def.params.iter().zip(&registered.params) {
            assert_eq!(param.id, actual.id, "{name}");
            assert_eq!(param.name, actual.name, "{name}-{}", param.id);
        }
        assert_eq!(labels.len(), def.params.len());
    }
}
