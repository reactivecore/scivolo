//! Type variables of candidates tried and not taken, left in the trees of by-name implicits.

use super::super::Typer;
use crate::tpd::TNodeId;
use tasty::TypeVars;

/// Tells whether the type of a tree in `tree` has a type variable discarded without an instance.
pub fn has_discarded_vars(t: &mut Typer<'_>, tree: TNodeId) -> bool {
    t.tpd.subtrees(tree).into_iter().any(|n| {
        let Some(tpe) = t.tpd.get(n).tpe else { return false };
        let tpe = t.zonk(tpe);
        let discarded = |v| t.constraint.instance(v).is_none() && !t.constraint.is_pending(v);
        t.u.any_part(tpe, &mut |u, part| u.var(part).is_some_and(discarded))
    })
}
