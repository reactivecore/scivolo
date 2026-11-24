//! The trees a pattern definition's variables share with its typed patterns and each other.

use super::Typer;
use crate::tpd::{TNodeId, Tpd, Tree as T};
use syntax::ast::NodeId;
use tasty::SymbolId;
use tasty::tags::SYNTHETIC;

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

    /// Marks the leaves of typed right-hand side `typed` of untyped `rhs` as copies of those of
    /// the one typed first from the same source if the trees have the same kinds and types: the
    /// variables of `val x, y = e` and `val x, y: T = e` share `e`'s identifiers and literals,
    /// typed in place. Inferred arguments and references to overloaded members are typed anew
    /// (dotty's implicit search and `adaptOverloaded`).
    fn share_rhs(&mut self, rhs: NodeId, typed: TNodeId) {
        let span = self.ast.span(rhs);
        if !span.exists() || span.is_synthetic() {
            return;
        }
        let Some(&first) = self.val_rhss.get(&(span.start(), span.end())) else {
            self.val_rhss.insert((span.start(), span.end()), typed);
            return;
        };
        let numbers = self.number_spans(rhs);
        let leaves = self.leaf_spans(rhs);
        let mut pairs = vec![(typed, first)];
        while let Some((copy, of)) = pairs.pop() {
            let (a, b) = (self.tpd.get(copy), self.tpd.get(of));
            let number = numbers.contains(&(a.span.start(), a.span.end()));
            if copy == of || number || std::mem::discriminant(&a.tree) != std::mem::discriminant(&b.tree) {
                continue;
            }
            let (copies, ofs) = (self.tpd.children(copy), self.tpd.children(of));
            let written = leaves.contains(&(a.span.start(), a.span.end()));
            match copies.is_empty() {
                true if (a.tpe, a.sym, a.span) == (b.tpe, b.sym, b.span)
                    && ofs.is_empty()
                    && written
                    && !a.sym.is_some_and(|s| self.is_overloaded_member(s)) =>
                {
                    self.tpd.mark_copy(copy, of)
                }
                true => {}
                false if copies.len() == ofs.len() => pairs.extend(copies.into_iter().zip(ofs)),
                false => {}
            }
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

    /// The source ranges of the number literals in untyped tree `id`, typed anew each time
    /// (dotty's `Number`).
    fn number_spans(&self, id: NodeId) -> Vec<(u32, u32)> {
        let number = |a: &syntax::ast::Ast, n| matches!(a.tree(n), syntax::ast::Tree::Number { .. });
        let numbers = self.ast.subtrees(id, &number).into_iter().map(|n| self.ast.span(n));
        numbers.map(|s| (s.start(), s.end())).collect()
    }

    /// The source ranges of the trees without children in untyped tree `id`.
    fn leaf_spans(&self, id: NodeId) -> Vec<(u32, u32)> {
        let leaf = |a: &syntax::ast::Ast, n| a.child_nodes(n).is_empty();
        let leaves = self.ast.subtrees(id, &leaf).into_iter().map(|n| self.ast.span(n));
        leaves.map(|s| (s.start(), s.end())).collect()
    }

    /// Whether term `sym`'s owner declares another member of its name.
    fn is_overloaded_member(&mut self, sym: SymbolId) -> bool {
        let symbol = self.u.symbol(sym);
        let (Some(owner), name) = (symbol.owner, symbol.name.clone()) else { return false };
        symbol.kind.is_term() && self.u.decls_named(owner, name.as_str()).len() > 1
    }

    /// Marks typed type tree `typed` of untyped `tpt` as a copy of the one typed first for `tpt`
    /// if it has its type: the variables of `val x, y: T` share one type tree.
    fn share_val_tpt(&mut self, tpt: NodeId, typed: TNodeId) {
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
