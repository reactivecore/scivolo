// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//   compiler/src/dotty/tools/dotc/core/MatchTypeTrace.scala
//! Warning E184 on match types whose selector matches none of their cases.

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::FxHashSet;
use syntax::ast::Span;
use syntax::diag::{ErrorMessageId, Message, MessageId};
use tasty::{Type, TypeId};

impl Typer<'_> {
    /// Warns (E184, dotty's `MatchTypeNoCases`) once for each match type in trees `roots` whose
    /// selector matches none of its cases and that refers to no type parameter or abstract type,
    /// as `M[Boolean]` with only `case Int`: at the name of the innermost term definition, a
    /// parameter, value or method, whose typed tree first holds it, a tree's parts before the tree
    /// and an inferred result type after the right-hand side, as dotty warns where it first
    /// reduces the type in a term's context. A type first held by a class or type definition
    /// outside a term definition is not warned about.
    pub fn warn_matches_no_case(&mut self, roots: &[TNodeId]) {
        let mut seen = FxHashSet::default();
        for &root in roots {
            let mut todo: Vec<(TNodeId, Option<Span>, bool)> = vec![(root, None, false)];
            while let Some((t, owner, visited)) = todo.pop() {
                let definition =
                    matches!(self.tpd.tree(t), T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. });
                if visited {
                    if let Some(tpe) = self.tpd.get(t).tpe.filter(|_| !definition) {
                        self.warn_no_match_parts(tpe, owner, &mut seen);
                    }
                    continue;
                }

                let owner = match self.tpd.tree(t) {
                    T::ValDef { .. } | T::DefDef { .. } if self.tpd.sym(t).is_some() => {
                        Some(self.tpd.span(t))
                    }
                    T::TypeDef { .. } => None,
                    _ => owner,
                };
                todo.push((t, owner, true));
                let children = self.in_typing_order(t);
                todo.extend(children.into_iter().rev().map(|c| (c, owner, false)));
            }
        }
    }

    /// The children of tree `t`, an inferred result type of a definition last.
    fn in_typing_order(&self, t: TNodeId) -> Vec<TNodeId> {
        let mut children = self.tpd.children(t).to_vec();
        if let T::ValDef { tpt, .. } | T::DefDef { tpt, .. } = *self.tpd.tree(t)
            && matches!(self.tpd.tree(tpt), T::TypeTree { inferred: true })
        {
            children.retain(|&c| c != tpt);
            children.push(tpt);
        }
        children
    }

    /// Warns at the point of `at`, if any, about the parts of `tpe` not in `seen` whose selector
    /// matches none of their cases, and adds them to `seen`.
    fn warn_no_match_parts(&mut self, tpe: TypeId, at: Option<Span>, seen: &mut FxHashSet<TypeId>) {
        let mut parts = Vec::new();
        self.u.for_each_part(tpe, &mut |u, x| {
            if matches!(u.ty(x), Type::Applied(..) | Type::Match { .. }) {
                parts.push(x);
            }
        });
        for part in parts {
            if seen.contains(&part) || !self.matches_no_case(part) {
                continue;
            }
            seen.insert(part);
            let Some(at) = at else { continue };
            if let Some(text) = self.no_matches_text(part) {
                let id = MessageId { code: ErrorMessageId::MatchTypeNoCases, kind: "Type", explained: false };
                self.warning_at(Span::at(at.point()), Message { text, id: Some(id) });
            }
        }
    }

    /// `Match type reduction failed since selector S …` for match type `t` (dotty's
    /// `MatchTypeTrace.noMatchesText`); `None` where a part is not shown as dotty shows it.
    fn no_matches_text(&mut self, t: TypeId) -> Option<String> {
        let m = self.u.underlying_match(t)?;
        let Type::Match { scrutinee, cases, .. } = *self.u.ty(m) else { return None };
        let scrut = self.plain_text_with(scrutinee, true)?;
        let cases = self.u.types_of(cases).to_vec();
        let cases = cases.into_iter().map(|c| self.case_text(c)).collect::<Option<Vec<_>>>()?;
        Some(format!(
            "Match type reduction failed since selector {scrut}\nmatches none of the cases\n\n    {}",
            cases.join("\n    ")
        ))
    }
}
