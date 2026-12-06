//! The trees a pattern definition's variables share with its typed patterns and each other.

use super::Typer;
use crate::tpd::{TNodeId, Tpd, Tree as T};
use rustc_hash::FxHashMap;
use syntax::ast::NodeId;
use tasty::SymbolId;
use tasty::tags::SYNTHETIC;

/// The trees typed once and taken or shared where typing reaches them again.
#[derive(Default)]
pub struct SharedTrees {
    /// Trees typed while completing a symbol, by the owner they were typed in, taken when typing
    /// reaches them.
    pub ahead: FxHashMap<NodeId, Vec<(SymbolId, TNodeId)>>,
    /// The typed type tree of each typed pattern's type tree, which a pattern definition's
    /// variable shares (dotty's `makePatDef`).
    pub pattern_tpts: FxHashMap<NodeId, TNodeId>,
    /// The first typed type tree of each value definition's type tree, which the other variables
    /// of `val x, y: T` share (dotty's `TypedAhead`).
    pub val_tpts: FxHashMap<NodeId, TNodeId>,
    /// The first typed right-hand side of each value definition of inferred type by its source
    /// range, which the other variables of `val x, y = e` share.
    pub val_rhss: FxHashMap<(u32, u32), TNodeId>,
    /// The first typed tree of each untyped tree marked `TYPED_IN_PLACE`.
    pub typed_in_place: FxHashMap<NodeId, TNodeId>,
}

impl Typer<'_> {
    /// Marks the typed type tree and right-hand side of value definition `sym`, by their
    /// untyped trees, or their parts, as copies of the trees dotty's typer shares them with.
    pub fn share_trees(
        &mut self,
        tpt: (NodeId, TNodeId),
        rhs: Option<(NodeId, TNodeId)>,
        sym: Option<SymbolId>,
    ) {
        self.share_pattern_tpt(tpt.0, tpt.1);
        let written =
            sym.is_some_and(|s| !self.is_param_or_accessor(s) && !self.u.symbol(s).flags.has(SYNTHETIC));
        if !written {
            return;
        }
        if !self.is_inferred_tpt(tpt.0) {
            self.share_val_tpt(tpt.0, tpt.1);
        }
        if let Some((rhs, typed)) = rhs {
            self.share_rhs(rhs, typed);
        }
    }

    /// Marks the parts of typed right-hand side `typed` of untyped `rhs` as copies of those of
    /// the one typed first from the same source (`share_typed_again`): the variables of
    /// `val x, y = e` and `val x, y: T = e` share `e`'s trees typed in place.
    fn share_rhs(&mut self, rhs: NodeId, typed: TNodeId) {
        let span = self.ast.span(rhs);
        if !span.exists() {
            return;
        }
        let Some(&first) = self.shared_trees.val_rhss.get(&(span.start(), span.end())) else {
            self.shared_trees.val_rhss.insert((span.start(), span.end()), typed);
            return;
        };
        self.share_typed_again((rhs, typed), first);
    }

    /// Marks the parts of typed type tree `typed` of untyped `tpt` as copies of those of the typed
    /// pattern's type tree that `tpt` is shared with, as dotty's typer shares them: its leaves and
    /// the annotation trees of its annotated type trees.
    fn share_pattern_tpt(&mut self, tpt: NodeId, typed: TNodeId) {
        let first = self.shared_trees.pattern_tpts.get(&tpt).copied();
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
        match self.shared_trees.val_tpts.get(&tpt).copied() {
            Some(first) if first != typed && self.tpd.tpe(first) == self.tpd.tpe(typed) => {
                self.tpd.mark_copy(typed, first)
            }
            Some(_) => {}
            None => {
                self.shared_trees.val_tpts.insert(tpt, typed);
            }
        }
    }
}

/// The pairs of typed tree `copy` and its descendants with `of`'s, if they have the same kinds,
/// types and spans.
pub fn same_trees(tpd: &Tpd, copy: TNodeId, of: TNodeId) -> Option<Vec<(TNodeId, TNodeId)>> {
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
