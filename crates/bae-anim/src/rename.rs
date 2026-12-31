//! What AE does to expressions when something they name is renamed: it runs
//! `app.project.autoFixExpressions(old, new)` (measured in AE 26.2.1 on
//! projects built from scratch):
//!
//! - only enabled expressions that fail after the rename change; one that
//!   still works (another comp's layer of the old name) stays;
//! - in those, every string literal that is exactly the old name, in double
//!   or single quotes, comments included, becomes the new name, escaped for
//!   its quotes; a longer name containing it (`"ctrlbox"`) stays;
//! - expressions on locked layers stay (AE stops there with an error).
//!
//! BAE does this in every command that gives something another name
//! ([`bae_model::commands::set_rename_follower`], `bae_motion::rename`), so the
//! rename and the expressions it fixes are one undo step. A script's
//! `layer.name = …` and `replaceSource(item, false)` leave the expressions, as
//! in AE.

use std::collections::BTreeSet;

use bae_model::{
    Change, Expression, Op, PrimPath, PrimView, Stage, Time, Transaction, name_literals,
    rename_literals,
};

use crate::Evaluator;

/// The kinds of prim expressions name: layers, comps, effects, masks,
/// shape items, text animators and footage.
const NAMED: &[&str] = &[
    "Layer",
    "Comp",
    "Effect",
    "Mask",
    "ShapeGroup",
    "Path",
    "Rect",
    "Ellipse",
    "Star",
    "Fill",
    "Stroke",
    "GradientFill",
    "GradientStroke",
    "ShapeOperator",
    "TextAnimator",
    "TextSelector",
    "Asset",
    "EssentialProperty",
];

/// The expressions that name `path`, called `old` until now, name it `new`.
pub fn follow_rename(tx: &mut Transaction<'_>, path: &PrimPath, old: &str, new: &str) {
    let named = tx
        .stage()
        .prim(path)
        .and_then(|v| v.prim_type().cloned())
        .is_some_and(|t| NAMED.contains(&t.as_str()));
    if !named {
        return;
    }
    fix_expressions(tx, old, new);
    // An effect nobody had renamed was found by its name in other languages too.
    let kind = (tx.stage().prim(path)).and_then(|v| {
        v.value(crate::schema::effect::MATCH_NAME)?
            .as_str()
            .map(str::to_owned)
    });
    let defaults = kind.map_or_else(Vec::new, |k| crate::default_effect_names(&k));
    for old in bae_model::effect::names_elsewhere(&defaults, old) {
        fix_expressions(tx, &old, new);
    }
}

/// AE's `autoFixExpressions(old, new)` (see the module): the expressions it
/// rewrote, by prim and attribute.
pub fn fix_expressions(tx: &mut Transaction<'_>, old: &str, new: &str) -> Vec<(PrimPath, String)> {
    fix(tx, old, new, false)
}

/// [`fix_expressions`] where nobody renamed anything: a text layer's name went with its text.
/// Those on locked layers are rewritten too (AE 26.2.1).
pub fn fix_expressions_of_locked_too(tx: &mut Transaction<'_>, old: &str, new: &str) {
    tx.allow_locked(|tx| fix(tx, old, new, true));
}

fn fix(
    tx: &mut Transaction<'_>,
    old: &str,
    new: &str,
    locked_too: bool,
) -> Vec<(PrimPath, String)> {
    if old.is_empty() || old == new {
        return Vec::new();
    }
    let mut known = std::mem::take(tx.memo::<WithExpressions>());
    known.follow(tx.stage(), tx.changes());
    let candidates = known.that_say(tx.stage(), old);
    *tx.memo() = known;
    if candidates.is_empty() {
        return Vec::new();
    }
    let mut evaluator = Evaluator::new();
    let broken: Vec<_> = candidates
        .into_iter()
        .filter(|(path, attr, _)| {
            let stage = tx.stage();
            let locked = stage
                .layer_of(path)
                .is_some_and(|l| stage.is_layer_locked(&l));
            (locked_too || !locked)
                && evaluator
                    .expression_error(stage, path, attr, Time::ZERO)
                    .is_some()
        })
        .collect();
    let mut fixed = Vec::new();
    for (path, attr, source) in broken {
        let rewritten = rename_literals(&source, old, new);
        if rewritten == source {
            continue;
        }
        let applied = tx.ensure_spec(&path).and_then(|()| {
            tx.apply(Op::SetExpression {
                path: path.clone(),
                attr: attr.clone(),
                expression: Some(Expression {
                    source: rewritten,
                    enabled: true,
                }),
            })
        });
        if applied.is_ok() {
            fixed.push((path, attr));
        }
    }
    fixed
}

/// Whether an expression has an error at the start.
pub fn expression_fails(stage: &Stage, path: &PrimPath, attr: &str) -> bool {
    let error = Evaluator::new().expression_error(stage, path, attr, Time::ZERO);
    error.is_some()
}

fn expression<'a>(view: &PrimView<'a>, attr: &str) -> Option<&'a Expression> {
    view.attr(attr)?.expression.as_ref()
}

/// The prims with an expression, and maybe some that had one: a script that renames 300 layers
/// goes through the project once.
#[derive(Default)]
struct WithExpressions {
    /// As of that many of the transaction's changes (0: not looked for yet).
    seen: usize,
    prims: BTreeSet<PrimPath>,
}

impl WithExpressions {
    fn follow(&mut self, stage: &Stage, changes: &[Change]) {
        // (What a prim refers to shows in it without a change of its own.)
        if self.seen == 0 || stage.may_refer() {
            self.prims.clear();
            self.find(stage, &PrimPath::root());
        } else {
            for change in &changes[self.seen..] {
                if let Change::AttrChanged { path, attr, .. } = change {
                    let view = stage.prim(path);
                    if view.is_some_and(|v| expression(&v, attr).is_some()) {
                        self.prims.insert(path.clone());
                    }
                    continue;
                }
                // (Also where one went: a weaker sublayer may have another there.)
                if let Change::PrimMoved { from, .. } = change {
                    self.find(stage, from);
                }
                self.find(stage, change.path());
            }
        }
        self.seen = changes.len();
    }

    /// Those at and below `path`.
    fn find(&mut self, stage: &Stage, path: &PrimPath) {
        if let Some(view) = stage.prim(path) {
            let mut attrs = view.attr_names().into_iter();
            if attrs.any(|attr| expression(&view, attr).is_some()) {
                self.prims.insert(path.clone());
            }
        }
        for child in stage.children(path) {
            self.find(stage, &child);
        }
    }

    /// Every enabled expression with a literal of `old`: its prim, attribute and source.
    fn that_say(&self, stage: &Stage, old: &str) -> Vec<(PrimPath, String, String)> {
        let literals = name_literals(old);
        let mut out = Vec::new();
        for path in &self.prims {
            let Some(view) = stage.prim(path) else {
                continue;
            };
            for attr in view.attr_names() {
                if let Some(e) = expression(&view, attr)
                    && e.enabled
                    && literals.iter().any(|name| e.source.contains(name))
                {
                    out.push((path.clone(), attr.to_owned(), e.source.clone()));
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A literal that is exactly the old name, in either quotes and in
    /// comments, takes the new name escaped for its quotes; a longer name
    /// containing it stays.
    #[test]
    fn literals_are_replaced_whole_in_their_quotes() {
        let src = r#"// thisComp.layer("ctrl")
thisComp.layer('ctrl') + thisComp.layer("ctrlbox")"#;
        assert_eq!(
            rename_literals(src, "ctrl", r#"q"uote"#),
            r#"// thisComp.layer("q\"uote")
thisComp.layer('q"uote') + thisComp.layer("ctrlbox")"#
        );
        assert_eq!(name_literals(r"a\b")[0], r#""a\\b""#);
    }
}
