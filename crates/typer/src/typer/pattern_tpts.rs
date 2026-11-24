//! The trees a pattern definition's variables share with its typed patterns and each other.

use super::Typer;
use crate::tpd::{TNodeId, Tpd, Tree as T};
use syntax::ast::{NodeId, Span};
use tasty::tags::SYNTHETIC;
use tasty::{SymbolId, Type};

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
    /// the one typed first from the same source if they have the same kinds and types: the
    /// variables of `val x, y = e` and `val x, y: T = e` share `e`'s identifiers and literals,
    /// typed in place, and a written tree all of whose parts are shared (dotty's `withType` and
    /// tree copiers keep a tree whose parts are kept). Inferred arguments, numbers and references
    /// to overloaded members are typed anew (dotty's implicit search, `Number` and
    /// `adaptOverloaded`).
    fn share_rhs(&mut self, rhs: NodeId, typed: TNodeId) {
        let span = self.ast.span(rhs);
        if !span.exists() {
            return;
        }
        let Some(&first) = self.val_rhss.get(&(span.start(), span.end())) else {
            self.val_rhss.insert((span.start(), span.end()), typed);
            return;
        };
        let written = WrittenParts { numbers: self.number_spans(rhs), all: self.written_spans(rhs) };
        self.share_part(typed, first, &written);
    }

    /// Marks typed tree `copy` as a copy of `of` if it and its parts are shared, else those of
    /// its parts that are (`share_rhs`); whether `copy` is marked.
    fn share_part(&mut self, copy: TNodeId, of: TNodeId, written: &WrittenParts) -> bool {
        let (a, b) = (self.tpd.get(copy), self.tpd.get(of));
        let range = span_range(a.span);
        let (copies, ofs) = (self.tpd.children(copy), self.tpd.children(of));
        if copy == of
            || written.numbers.contains(&range)
            || std::mem::discriminant(&a.tree) != std::mem::discriminant(&b.tree)
            || copies.len() != ofs.len()
        {
            return false;
        }
        let kept = self.is_kept(copy, of, written);

        let mut all = true;
        for (c, o) in copies.into_iter().zip(ofs) {
            all &= self.share_part(c, o, written);
        }

        let shared = kept && all;
        if shared {
            self.tpd.mark_copy(copy, of);
        }
        shared
    }

    /// Whether dotty's typer keeps written tree `copy` as `of` when it keeps their parts: of
    /// the same type, symbol and source, not a tree it adds around a written one (an `apply`
    /// or `()` it inserts, at the part's source), an inferred type tree, an application of a
    /// method type, which it builds anew, or a reference to an overloaded member.
    fn is_kept(&mut self, copy: TNodeId, of: TNodeId, written: &WrittenParts) -> bool {
        let (a, b) = (self.tpd.get(copy), self.tpd.get(of));
        let range = span_range(a.span);
        let applied = matches!(a.tree, T::Apply { .. } | T::TypeApply { .. });
        let inferred = matches!(a.tree, T::TypeTree { inferred: true });
        let (tpe, sym) = (a.tpe, a.sym);
        if (a.tpe, a.sym, a.span) != (b.tpe, b.sym, b.span)
            || range.0 == range.1
            || !written.all.contains(&range)
            || inferred
        {
            return false;
        }
        let wraps_part = self.tpd.children(copy).into_iter().any(|c| span_range(self.tpd.span(c)) == range);
        let method = tpe.is_some_and(|t| matches!(self.u.ty(t), Type::Method { .. } | Type::Poly { .. }));
        !wraps_part && !(applied && method) && !sym.is_some_and(|s| self.is_overloaded_member(s))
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

    /// The source ranges of untyped tree `id` and its parts.
    fn written_spans(&self, id: NodeId) -> Vec<(u32, u32)> {
        let mut parts = Vec::new();
        self.ast.for_each_tree(id, &mut |n| {
            let s = self.ast.span(n);
            parts.push((s.start(), s.end()));
            true
        });
        parts
    }

    /// Whether term `sym`'s owner declares another term of its name.
    fn is_overloaded_member(&mut self, sym: SymbolId) -> bool {
        let symbol = self.u.symbol(sym);
        let (Some(owner), name, term) = (symbol.owner, symbol.name.clone(), symbol.kind.is_term()) else {
            return false;
        };
        let decls = self.u.decls_named(owner, name.as_str());
        term && decls.into_iter().filter(|&d| self.u.symbol(d).kind.is_term()).count() > 1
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

/// The source range of `s`.
fn span_range(s: Span) -> (u32, u32) {
    (s.start(), s.end())
}

/// The source ranges of a right-hand side's untyped trees and of its number literals.
struct WrittenParts {
    numbers: Vec<(u32, u32)>,
    all: Vec<(u32, u32)>,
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
