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

/// Gives the outermost definitions in `t`, but in the calls of `Inlined` trees, owner `owner`.
pub fn reown(tpd: &Tpd, u: &mut Universe, t: TNodeId, owner: SymbolId) {
    let (mut todo, mut defs) = (vec![t], Vec::new());
    while let Some(n) = todo.pop() {
        let tree = tpd.tree(n);
        if matches!(tree, T::DefDef { .. } | T::ValDef { .. } | T::TypeDef { .. } | T::Bind { .. }) {
            defs.extend(tpd.sym(n));
        }
        todo.extend(tpd.children(n).into_iter().filter(|&c| !is_kept_call(tree, c)));
    }
    let defined: FxHashSet<SymbolId> = defs.iter().copied().collect();
    for s in defs {
        if u.owner_past_dummy(s).is_some_and(|o| !defined.contains(&o)) {
            u.move_with_block(s, owner);
        }
    }
}
