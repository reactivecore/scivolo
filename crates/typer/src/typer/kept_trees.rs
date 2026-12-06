//! The trees dotty's typer keeps when it types an untyped tree again: `withType` and the tree
//! copiers return a tree whose parts and type are kept.

use super::Typer;
use crate::tpd::{TNodeId, Tpd, Tree as T};
use syntax::ast::{Attrs, NodeId, Span, Tree as S};
use tasty::{SymbolId, Type};

impl Typer<'_> {
    /// Marks the parts of `typed`, typed again from untyped tree `tree`, as copies of those of
    /// `first`, typed from it before, if they have the same kinds and types: its identifiers and
    /// literals, typed in place, and a written tree all of whose parts are kept. Inferred
    /// arguments, numbers and references to overloaded members are typed anew (dotty's implicit
    /// search, `Number` and `adaptOverloaded`).
    pub fn share_typed_again(&mut self, (tree, typed): (NodeId, TNodeId), first: TNodeId) {
        let written = WrittenParts { numbers: self.number_spans(tree), all: self.written_parts(tree) };
        self.share_part(typed, first, &written);
    }

    /// Marks `typed`, typed from untyped tree `tree` marked `TYPED_IN_PLACE`, and its parts as
    /// copies of those of the tree typed first from `tree` where they are typed in place (dotty's
    /// `withType` and tree copiers on a tree typed before, see `share_in_place`).
    pub fn share_typed_in_place(&mut self, tree: NodeId, typed: TNodeId) {
        if !self.ast.attrs(tree).contains(Attrs::TYPED_IN_PLACE) {
            return;
        }
        let first = *self.shared_trees.typed_in_place.entry(tree).or_insert(typed);
        share_in_place(&mut self.tpd, (typed, first), false);
    }

    /// Marks typed tree `copy` as a copy of `of` if it and its parts are kept, else those of its
    /// parts that are; whether `copy` is marked.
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
    /// the same type, symbol and source and of the kind of the untyped tree there (not an
    /// `apply` or `()` it inserts), not an inferred type tree, an application of a method type,
    /// which it builds anew, or a reference to an overloaded method.
    fn is_kept(&mut self, copy: TNodeId, of: TNodeId, written: &WrittenParts) -> bool {
        let (a, b) = (self.tpd.get(copy), self.tpd.get(of));
        let range = span_range(a.span);
        let applied = matches!(a.tree, T::Apply { .. } | T::TypeApply { .. });
        let inferred = matches!(a.tree, T::TypeTree { inferred: true });
        let part = (range, typed_kind(&a.tree));
        let (tpe, sym) = (a.tpe, a.sym);
        if (a.tpe, a.sym, a.span) != (b.tpe, b.sym, b.span)
            || range.0 == range.1
            || !written.all.contains(&part)
        {
            return false;
        }
        let method = tpe.is_some_and(|t| matches!(self.u.ty(t), Type::Method { .. } | Type::Poly { .. }));
        !inferred && !(applied && method) && !sym.is_some_and(|s| self.is_overloaded_member(s))
    }

    /// The source ranges of the number literals in untyped tree `id`, typed anew each time
    /// (dotty's `Number`).
    fn number_spans(&self, id: NodeId) -> Vec<(u32, u32)> {
        let number = |a: &syntax::ast::Ast, n| matches!(a.tree(n), S::Number { .. });
        let numbers = self.ast.subtrees(id, &number).into_iter().map(|n| self.ast.span(n));
        numbers.map(span_range).collect()
    }

    /// The source ranges and kinds of untyped tree `id` and its parts.
    fn written_parts(&self, id: NodeId) -> Vec<((u32, u32), PartKind)> {
        let mut parts = Vec::new();
        self.ast.for_each_tree(id, &mut |n| {
            parts.push((span_range(self.ast.span(n)), untyped_kind(self.ast.tree(n))));
            true
        });
        parts
    }

    /// Whether term `sym`, not a constructor, has an owner that declares another term of its
    /// name.
    fn is_overloaded_member(&mut self, sym: SymbolId) -> bool {
        if self.u.is_constructor(sym) {
            return false;
        }
        let symbol = self.u.symbol(sym);
        let (Some(owner), name, term) = (symbol.owner, symbol.name.clone(), symbol.kind.is_term()) else {
            return false;
        };
        let decls = self.u.decls_named(owner, name.as_str());
        term && decls.into_iter().filter(|&d| self.u.symbol(d).kind.is_term()).count() > 1
    }
}

/// The kind of a tree, as far as it tells a tree the typer adds from a written one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PartKind {
    Ident,
    Select,
    Apply,
    TypeApply,
    New,
    Other,
}

fn untyped_kind(tree: &S) -> PartKind {
    match tree {
        S::Ident { .. } => PartKind::Ident,
        S::Select { .. } => PartKind::Select,
        S::Apply { .. } => PartKind::Apply,
        S::TypeApply { .. } => PartKind::TypeApply,
        S::New { .. } => PartKind::New,
        _ => PartKind::Other,
    }
}

fn typed_kind(tree: &T) -> PartKind {
    match tree {
        T::Ident { .. } => PartKind::Ident,
        T::Select { .. } => PartKind::Select,
        T::Apply { .. } => PartKind::Apply,
        T::TypeApply { .. } => PartKind::TypeApply,
        T::New { .. } => PartKind::New,
        _ => PartKind::Other,
    }
}

/// Marks typed tree `copy` and its parts as copies of `of`'s, each where it has the kind, type,
/// symbol and span of `of`'s, is not a type tree the typer adds as a part (one dotty builds anew,
/// e.g. the `Function1` of `Int => Int`) and all its parts are marked; whether `copy` is one
/// tree with `of`.
fn share_in_place(tpd: &mut Tpd, (copy, of): (TNodeId, TNodeId), part: bool) -> bool {
    if copy == of {
        return true;
    }
    let (copies, ofs) = (tpd.children(copy), tpd.children(of));
    let (a, b) = (tpd.get(copy), tpd.get(of));
    if std::mem::discriminant(&a.tree) != std::mem::discriminant(&b.tree) || copies.len() != ofs.len() {
        return false;
    }
    let same = (a.tpe, a.sym, a.span) == (b.tpe, b.sym, b.span)
        && !(part && matches!(a.tree, T::TypeTree { .. }))
        && (!copies.is_empty() || a.tree == b.tree);

    let mut parts = true;
    for pair in copies.into_iter().zip(ofs) {
        parts &= share_in_place(tpd, pair, true);
    }

    let shared = same && parts;
    if shared {
        tpd.mark_copy(copy, of);
    }
    shared
}

/// The source range of `s`.
fn span_range(s: Span) -> (u32, u32) {
    (s.start(), s.end())
}

/// The source ranges of an untyped tree's number literals and of its parts with their kinds.
struct WrittenParts {
    numbers: Vec<(u32, u32)>,
    all: Vec<((u32, u32), PartKind)>,
}
