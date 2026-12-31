//! What a sublayer calls things and says in expressions, and who wrote it (for
//! [`crate::crossed`]).

use loro::{ContainerID, ContainerTrait as _, ID, LoroMap, TreeID, ValueOrContainer};

use super::{K_ATTRS, K_EXPR, K_KEYS, K_NAME, K_VALUE, Node, Revert, Sublayer, time_key};
use crate::attr::{AttrSpec, Expression};
use crate::path::PrimPath;
use crate::time::Time;

impl Sublayer {
    /// The key of an expression in the map of its attribute.
    pub(crate) const EXPRESSION: &'static str = K_EXPR;

    pub(crate) fn expression(&self, path: &PrimPath, attr: &str) -> Option<&Expression> {
        self.attr(path, attr)?.expression.as_ref()
    }

    /// Every expression: its prim, the node of that, its attribute.
    pub(crate) fn expressions(
        &self,
    ) -> impl Iterator<Item = (&PrimPath, TreeID, &str, &Expression)> {
        self.nodes.iter().flat_map(|(id, node)| {
            let said = node.spec.attrs.iter();
            said.filter_map(|(attr, says)| {
                let expression = says.expression.as_ref()?;
                Some((&node.path, *id, attr.as_str(), expression))
            })
        })
    }

    /// Where the prims at and below `path` have one.
    pub(crate) fn expressions_below(&self, path: &PrimPath) -> Vec<(TreeID, String)> {
        let below = self.node_id(path).map(|id| self.subtree_ids(id));
        let mut found = Vec::new();
        for id in below.unwrap_or_default() {
            let attrs = self.nodes.get(&id).map(|node| node.spec.attrs.iter());
            let with = attrs.into_iter().flatten();
            let with = with.filter(|(_, says)| says.expression.is_some());
            found.extend(with.map(|(attr, _)| (id, attr.as_str().to_owned())));
        }
        found
    }

    pub(crate) fn shown_name(&self, node: TreeID) -> Option<&str> {
        self.nodes.get(&node)?.shown_name(node)
    }

    pub(crate) fn own_name(&self, node: TreeID) -> Option<&str> {
        self.nodes.get(&node).and_then(|n| Node::own_name(n))
    }

    /// The prim an edit of an undo step is about, as it is now.
    pub(crate) fn reverts(&self, revert: &Revert) -> Option<TreeID> {
        match revert.node {
            Some(first) => Some(self.reborn.now(first)),
            None => self.node_id(revert.op.path()),
        }
    }

    /// The last op of this program.
    pub(crate) fn last_own_op(&self) -> ID {
        let me = self.doc.peer_id();
        let end = self.doc.oplog_vv().get(&me).copied().unwrap_or(0);
        ID::new(me, end - 1)
    }

    /// The map in the document that holds an attribute.
    pub(crate) fn attr_map(&self, node: TreeID, attr: &str) -> Option<ContainerID> {
        Some(self.map_of(node, attr)?.id())
    }

    fn map_of(&self, node: TreeID, attr: &str) -> Option<LoroMap> {
        let map = |v: Option<ValueOrContainer>| match v {
            Some(ValueOrContainer::Container(loro::Container::Map(map))) => Some(map),
            _ => None,
        };
        let attrs = map(self.tree.get_meta(node).ok()?.get(K_ATTRS))?;
        map(attrs.get(attr))
    }

    /// Whether the value of the attribute, or one of the keyframes `below` has, was ever said
    /// here. (Asked of an attribute that says none of them now.)
    pub(crate) fn has_taken_away(&self, path: &PrimPath, attr: &str, below: &AttrSpec) -> bool {
        let map = self.node_id(path).and_then(|node| self.map_of(node, attr));
        let Some(map) = map else {
            return false;
        };
        let keys = match map.get(K_KEYS) {
            Some(ValueOrContainer::Container(loro::Container::Map(keys))) => Some(keys),
            _ => None,
        };
        let was = |time: &Time| {
            let keys = keys.as_ref();
            keys.is_some_and(|keys| keys.get_last_editor(&time_key(*time)).is_some())
        };
        map.get_last_editor(K_VALUE).is_some() || below.keyframes.keys().any(was)
    }

    /// Who wrote the expression of the attribute in `map` last.
    pub(crate) fn who_wrote(&self, map: &ContainerID) -> Option<u64> {
        match self.doc.get_container(map.clone())? {
            loro::Container::Map(map) => map.get_last_editor(K_EXPR),
            _ => None,
        }
    }

    /// Who gave `node` the name it has.
    pub(crate) fn who_named(&self, node: TreeID) -> Option<u64> {
        match self.own_name(node) {
            Some(_) => self.map_of(node, "name")?.get_last_editor(K_VALUE),
            None => self.tree.get_meta(node).ok()?.get_last_editor(K_NAME),
        }
    }

    pub(crate) fn take_renamed(&mut self) -> Vec<(TreeID, String)> {
        std::mem::take(&mut self.renamed)
    }
}
