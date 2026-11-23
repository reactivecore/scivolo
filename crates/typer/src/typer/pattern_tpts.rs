//! The type trees a pattern definition's variables share with its typed patterns and each other.

use super::Typer;
use crate::tpd::{TNodeId, Tpd, Tree as T};
use syntax::ast::NodeId;
use tasty::SymbolId;
use tasty::tags::SYNTHETIC;

impl Typer<'_> {
    /// Marks typed type tree `typed` of a value definition's untyped `tpt`, or its parts, as
    /// copies of the trees dotty's typer shares it with.
    pub fn share_tpt(&mut self, tpt: NodeId, typed: TNodeId, sym: Option<SymbolId>) {
        self.share_pattern_tpt(tpt, typed);
        let written =
            sym.is_some_and(|s| !self.is_param_or_accessor(s) && !self.u.symbol(s).flags.has(SYNTHETIC));
        if written {
            self.share_val_tpt(tpt, typed);
        }
    }

    /// Marks the parts of typed type tree `typed` of untyped `tpt` as copies of those of the typed
    /// pattern's type tree that `tpt` is shared with, as dotty's typer shares them: its leaves and
    /// the annotation trees of its annotated type trees.
    fn share_pattern_tpt(&mut self, tpt: NodeId, typed: TNodeId) {
        let first = self.pattern_tpts.get(&tpt).copied();
        let Some(pairs) = first.and_then(|of| same_trees(&self.tpd, typed, of)) else { return };
        let annots: Vec<TNodeId> = (pairs.iter())
            .filter_map(|&(c, _)| match *self.tpd.tree(c) {
                T::Annotated { annot, .. } => Some(annot),
                _ => None,
            })
            .collect();
        for (copy, of) in pairs {
            if self.tpd.children(copy).is_empty() || annots.contains(&copy) {
                self.tpd.mark_copy(copy, of);
            }
        }
    }

    /// Marks typed type tree `typed` of untyped `tpt` as a copy of the one typed first for `tpt`
    /// if it has its type: the variables of `val x, y: T` share one type tree.
    fn share_val_tpt(&mut self, tpt: NodeId, typed: TNodeId) {
        if self.is_inferred_tpt(tpt) {
            return;
        }
        match self.val_tpts.get(&tpt).copied() {
            Some(first) if first != typed && self.tpd.tpe(first) == self.tpd.tpe(typed) => {
                self.tpd.mark_copy(typed, first)
            }
            Some(_) => {}
            None => {
                self.val_tpts.insert(tpt, typed);
            }
        }
    }
}

/// The pairs of typed tree `copy` and its descendants with `of`'s, if they have the same kinds,
/// types and spans.
fn same_trees(tpd: &Tpd, copy: TNodeId, of: TNodeId) -> Option<Vec<(TNodeId, TNodeId)>> {
    let (a, b) = (tpd.get(copy), tpd.get(of));
    let same = std::mem::discriminant(&a.tree) == std::mem::discriminant(&b.tree)
        && (a.tpe, a.sym, a.span) == (b.tpe, b.sym, b.span);
    let (copies, ofs) = (tpd.children(copy), tpd.children(of));
    if copy == of || !same || copies.len() != ofs.len() {
        return None;
    }
    let mut pairs = vec![(copy, of)];
    for (c, o) in copies.into_iter().zip(ofs) {
        pairs.extend(same_trees(tpd, c, o)?);
    }
    Some(pairs)
}
