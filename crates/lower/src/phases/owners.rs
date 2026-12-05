use super::walk::subtrees;
use crate::Lower;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

/// Makes `to` the owner of the definitions under `t` that `from` owns (dotty's `changeOwner`),
/// recording `from` as their original owner (`Lower::original_owner`).
pub fn reown(l: &mut Lower, t: TNodeId, from: SymbolId, to: SymbolId) {
    for s in subtrees(l.tpd, t) {
        let defines = matches!(
            l.tpd.tree(s),
            Tree::ValDef { .. }
                | Tree::DefDef { .. }
                | Tree::TypeDef { .. }
                | Tree::Bind { .. }
                | Tree::Labeled { .. }
        );
        if let Some(d) = l.tpd.sym(s).filter(|&d| defines && l.u.symbol(d).owner == Some(from)) {
            l.u.set_owner(d, to);
            l.reowned.entry(d).or_insert(from);
        }
    }
}
