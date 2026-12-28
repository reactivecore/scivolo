//! The owners of the definitions in the copies of a macro's quotes and of their hole fillings.

use super::Inlining;
use super::changed_owners::is_kept_call;
use crate::tpd::{TNodeId, Tpd, Tree as T};
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::{SymbolId, Universe};

impl Inlining<'_> {
    /// Records the innermost definition enclosing each hole of `holes` in `t`, `owner` outside.
    pub fn hole_owners<V>(
        &self,
        t: TNodeId,
        owner: Option<SymbolId>,
        holes: &FxHashMap<TNodeId, V>,
        out: &mut FxHashMap<TNodeId, SymbolId>,
    ) {
        if let Some(o) = owner.filter(|_| holes.contains_key(&t)) {
            out.insert(t, o);
        }
        let inner = match self.tpd.tree(t) {
            T::DefDef { .. } | T::ValDef { .. } => self.tpd.sym(t).or(owner),
            _ => owner,
        };
        for c in self.tpd.traversed(t) {
            self.hole_owners(c, inner, holes, out);
        }
    }

    /// Gives the outermost definitions in copy `t` owner `owner`.
    pub fn reown(&mut self, t: TNodeId, owner: SymbolId) {
        reown(self.tpd, self.u, t, owner);
    }
}

/// Gives the definitions in `t`, but in the calls of `Inlined` trees, that have the owner of the
/// first one the owner `owner`, as dotty's `changeOwnerOfTree`, and those of another value or method
/// that is not defined in `t` the innermost one of `t` around them, else `owner`. The members of a
/// refinement keep its class.
pub fn reown(tpd: &Tpd, u: &mut Universe, t: TNodeId, owner: SymbolId) {
    let (mut todo, mut defs) = (vec![(t, owner)], Vec::new());
    while let Some((n, around)) = todo.pop() {
        let tree = tpd.tree(n);
        let mut inner = around;
        if matches!(tree, T::DefDef { .. } | T::ValDef { .. } | T::TypeDef { .. } | T::Bind { .. }) {
            defs.extend(tpd.sym(n).map(|s| (s, around)));
            let value = matches!(tree, T::DefDef { .. } | T::ValDef { .. });
            inner = tpd.sym(n).filter(|_| value).unwrap_or(around);
        }
        let children = tpd.children(n).into_iter().filter(|&c| !is_kept_call(tree, c));
        todo.extend(children.rev().map(|c| (c, inner)));
    }

    let defined: FxHashSet<SymbolId> = defs.iter().map(|&(s, _)| s).collect();
    let first = defs.first().and_then(|&(s, _)| u.owner_past_dummy(s));
    for (s, around) in defs {
        let Some(old) = u.owner_past_dummy(s).filter(|o| *o != owner && !defined.contains(o)) else {
            continue;
        };
        if Some(old) == first {
            u.move_with_block(s, owner);
        } else if u.symbol(old).kind.is_term() {
            u.move_with_block(s, around);
        }
    }
}
