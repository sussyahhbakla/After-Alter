//! Opinions that say only a part of a property. Up to BAE 0.2.6, an agent that
//! wrote an expression into its own sublayer said that and nothing else, over the
//! value and the keyframes a person had given the property: the strongest opinion
//! counts as a whole, so those were hidden. (Since then such an edit begins with
//! what is shown: [`Transaction::apply_edit_to`](crate::Transaction::apply_edit_to).)
//! What such versions left in a project is completed here. An agent can also have taken the
//! value and the keyframes away, and left the expression: the document knows of what was there.

use std::sync::atomic::Ordering;

use crate::attr::AttrSpec;
use crate::event::Change;
use crate::ids::{AuthorId, SublayerId};
use crate::op::Op;
use crate::path::PrimPath;
use crate::stage::Stage;

fn says_only_an_expression(spec: &AttrSpec) -> bool {
    let nothing_else = spec.value.is_none() && spec.keyframes.is_empty();
    nothing_else && spec.expression.is_some() && !spec.is_nothing()
}

impl Stage {
    /// What `sublayer` says about the attribute, when that is only an expression,
    /// with the value and the keyframes that are said below it. `None` when it
    /// says more, or did before those were taken away in it, or there is nothing below.
    pub fn made_whole(
        &self,
        sublayer: &SublayerId,
        path: &PrimPath,
        attr: &str,
    ) -> Option<AttrSpec> {
        let says = |id: &SublayerId| self.sublayer(id)?.attr(path, attr);
        let own = says(sublayer).filter(|spec| says_only_an_expression(spec))?;
        let below = self.stack.iter().skip_while(|id| *id != sublayer).skip(1);
        let below = below
            .filter_map(says)
            .find(|s| !says_only_an_expression(s))?;
        let has = below.value.is_some() || !below.keyframes.is_empty();
        let taken = has && self.sublayer(sublayer)?.has_taken_away(path, attr, below);
        (has && !taken).then(|| AttrSpec {
            expression: own.expression.clone(),
            ..below.clone()
        })
    }

    /// The opinions [`Self::made_whole`] has more to say about.
    fn parts(&self) -> impl Iterator<Item = (&SublayerId, &PrimPath, &str)> {
        let above_others = self.stack.iter().rev().skip(1);
        let layers = above_others.filter_map(|id| Some((id, self.sublayer(id)?)));
        let specs = layers.flat_map(|(id, layer)| {
            let specs = layer.paths().filter_map(|p| Some((p, layer.spec(p)?)));
            specs.map(move |(path, spec)| (id, path, spec))
        });
        let parts = specs.flat_map(|(id, path, spec)| {
            let part = spec
                .attrs
                .iter()
                .filter(|(_, a)| says_only_an_expression(a));
            part.map(move |(name, _)| (id, path, name.as_str()))
        });
        parts.filter(|(id, path, name)| self.made_whole(id, path, name).is_some())
    }

    /// Whether there are any. (Asked all the time; looked for once per change.)
    pub(crate) fn has_parts(&self) -> bool {
        let looked = self.whole_at.load(Ordering::Relaxed);
        if looked == self.revision() {
            return false;
        }
        let has = self.parts().next().is_some();
        if !has {
            self.whole_at.store(self.revision(), Ordering::Relaxed);
        }
        has
    }

    /// Completes them. Several may do it at once: they write the same.
    pub(crate) fn fill_parts(&mut self, sublayers: &mut Vec<SublayerId>) -> Vec<Change> {
        let parts = self.parts();
        let parts: Vec<_> = parts
            .filter_map(|(id, path, attr)| {
                let spec = Some(self.made_whole(id, path, attr)?);
                let (path, attr) = (path.clone(), attr.to_owned());
                Some((id.clone(), Op::SetAttr { path, attr, spec }))
            })
            .collect();
        let author = AuthorId::system();
        let step = serde_json::json!({ "author": author, "label": "Complete Properties" });
        let step = step.to_string();
        let mut changes = Vec::new();
        for (id, op) in parts {
            let layer = self.sublayers.get_mut(&id).expect("in the stack");
            match layer.apply(&op) {
                Ok(applied) => changes.extend(applied.changes),
                Err(error) => tracing::warn!("{id}: {error}"),
            }
            layer.commit(&step);
            if !sublayers.contains(&id) {
                sublayers.push(id);
            }
        }
        changes
    }
}
