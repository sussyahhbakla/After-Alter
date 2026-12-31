//! Arithmetic with lists: After Effects gives its `Array` the operators `+`, `-`, `*` and
//! `/`, which work as in its (legacy) expressions: `position + [10, 0]`, `scale / 100`.
//! Measured in AE 26.2.1 (`tests/engine.rs`).

use super::{R, list, method};
use crate::heap::*;
use crate::number::string_to_number;
use crate::vm::{ErrorKind, NativeCall, Vm};

const NO_VALUE: &str =
    "Undefined value used in expression (could be an out of range array subscript?)";
const NO_NUMBER: &str = "invalid numeric result (divide by zero?)";
const TOO_MANY: &str = "array piece can\u{2019}t expand to more than one value";

/// What an operand is not a list of numbers for.
type Why = String;

pub fn install(vm: &mut Vm) {
    let proto = vm.realm.array_proto;
    method(vm, proto, "+", 2, |vm, c| {
        let (a, b) = operands(c);
        let sum = numbers(vm, &a).and_then(|a| match &b {
            Some(b) => Ok(together(a, numbers(vm, b)?, |a, b| a + b)),
            None => Ok(a),
        });
        // AE has no sum for a text that is no number and stops. Here a list still shows in
        // a sentence: scripts written for BAE do that.
        let blank = |v: &Value| matches!(v, Value::String(s) if s.to_rust().trim().is_empty());
        match (sum, b) {
            (Ok(sum), b) if !blank(&a) && !b.as_ref().is_some_and(blank) => Ok(result(vm, sum)),
            (_, Some(b)) => vm.add(&a, &b),
            (_, None) => Ok(Value::Number(vm.to_number(&a)?)),
        }
    });
    method(vm, proto, "-", 2, |vm, c| {
        let (a, b) = operands(c);
        let difference = numbers(vm, &a).and_then(|a| match &b {
            Some(b) => Ok(together(a, numbers(vm, b)?, |a, b| a - b)),
            None => Ok(a.into_iter().map(|n| -n).collect()),
        });
        or_stop(vm, difference)
    });
    method(vm, proto, "*", 2, |vm, c| {
        let (a, b) = operands(c);
        let b = b.unwrap_or(Value::Undefined);
        let product = numbers(vm, &a).and_then(|a| {
            let b = numbers(vm, &b)?;
            match (&a[..], &b[..]) {
                ([by], of) | (of, [by]) => Ok(of.iter().map(|n| n * by).collect()),
                _ => Err("Bad argument: one argument to mul() must be a scalar".into()),
            }
        });
        or_stop(vm, product)
    });
    method(vm, proto, "/", 2, |vm, c| {
        let (a, b) = operands(c);
        let b = b.unwrap_or(Value::Undefined);
        let quotient = numbers(vm, &a).and_then(|a| match numbers(vm, &b)?[..] {
            [0.0] => Err(NO_NUMBER.into()),
            [by] => Ok(a.iter().map(|n| n / by).collect()),
            _ => Err("Bad argument: second argument to div() must be a scalar".into()),
        });
        or_stop(vm, quotient)
    });
}

/// The left and the right one; an operator before a list has none on the right.
fn operands(c: &NativeCall) -> (Value, Option<Value>) {
    let this = c.this.clone();
    match (c.args.first(), c.args.get(1)) {
        (Some(other), Some(Value::Bool(true))) => (other.clone(), Some(this)),
        (other, _) => (this, other.cloned()),
    }
}

/// The numbers of a list, or the one a value is.
fn numbers(vm: &mut Vm, v: &Value) -> Result<Vec<f64>, Why> {
    let Value::Object(o) = v else {
        return Ok(vec![one(v)?]);
    };
    if !matches!(vm.heap.get(*o).kind, Kind::Array { .. }) {
        let class = vm.class_name(*o);
        return Err(format!(
            "Object of type {class} found where a Number, Array, or Property is needed"
        ));
    }
    let items = list(vm, *o).map_err(|_| NO_VALUE.to_owned())?;
    if items.is_empty() {
        return Err(NO_VALUE.into());
    }
    let mut all = Vec::with_capacity(items.len());
    for item in &items {
        all.push(match item {
            // (A list of one in a list is that one. No deeper: a list may be in itself.)
            Value::Object(inner) if matches!(vm.heap.get(*inner).kind, Kind::Array { .. }) => {
                match &list(vm, *inner).map_err(|_| NO_VALUE.to_owned())?[..] {
                    [only] => one(only)?,
                    _ => return Err(TOO_MANY.into()),
                }
            }
            item => one(item)?,
        });
    }
    Ok(all)
}

fn one(v: &Value) -> Result<f64, Why> {
    let n = match v {
        Value::Number(n) => *n,
        Value::Bool(b) => f64::from(*b),
        Value::Null => 0.0,
        Value::String(s) => string_to_number(&s.units),
        Value::Undefined | Value::Hole => return Err(NO_VALUE.into()),
        Value::Object(_) => return Err(NO_NUMBER.into()),
    };
    n.is_finite().then_some(n).ok_or_else(|| NO_NUMBER.into())
}

/// Number by number, zeros where the shorter one has none.
fn together(a: Vec<f64>, b: Vec<f64>, f: fn(f64, f64) -> f64) -> Vec<f64> {
    let at = |of: &[f64], i: usize| of.get(i).copied().unwrap_or(0.0);
    (0..a.len().max(b.len()))
        .map(|i| f(at(&a, i), at(&b, i)))
        .collect()
}

/// A list, or the number if it is one.
fn result(vm: &mut Vm, numbers: Vec<f64>) -> Value {
    match numbers[..] {
        [n] => Value::Number(n),
        _ => Value::Object(vm.new_array(numbers.into_iter().map(Value::Number).collect())),
    }
}

fn or_stop(vm: &mut Vm, numbers: Result<Vec<f64>, Why>) -> R {
    match numbers {
        Ok(numbers) => Ok(result(vm, numbers)),
        Err(why) => vm.throw(ErrorKind::Error, &why),
    }
}
