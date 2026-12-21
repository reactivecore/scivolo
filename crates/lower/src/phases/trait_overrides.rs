//! The methods of local traits that keep their signature where they use local values
//! (`trait_lazies::split`).

use super::local_free::is_method;
use crate::Lower;
use crate::symbols::has;
use tasty::tags::{LAZY, PRIVATE};
use tasty::{Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// Records in `trait_split` the concrete, non-private methods of local traits `traits`: those a
/// class may override or overload, so their erased signature stays the same.
pub fn mark_split(l: &mut Lower, traits: &[SymbolId]) {
    for &t in traits {
        for m in l.u.decls(t).unwrap_or_default() {
            let plain = l.u.symbol(m).kind == Kind::Def
                && is_method(l, Some(m))
                && ![LAZY, PRIVATE].iter().any(|&f| has(l.u, m, f))
                && !l.u.is_module(m)
                && !l.u.is_deferred(m);
            if plain {
                l.lifted.trait_split.insert(m);
            }
        }
    }
}

/// Whether `t` selects a member of `super`.
pub fn on_super(l: &Lower, t: TNodeId) -> bool {
    let Tree::Select { qualifier, .. } = *l.tpd.tree(t) else { return false };
    matches!(l.tpd.tree(qualifier), Tree::Super { .. })
}
