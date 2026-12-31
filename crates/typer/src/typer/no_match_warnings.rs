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
    /// as `M[Boolean]` with only `case Int`, also one a reduction reaches: at the name of the
    /// innermost term definition, a parameter, value or method, whose typed tree first holds it,
    /// a tree's parts before the tree and an inferred result type after the right-hand side, as
    /// dotty warns where it first reduces the type in a term's context; in a class parent, at the
    /// class's constructor. A type first held by a class or type definition elsewhere outside a
    /// term definition is not warned about. A reduction refused here, as of `Rec[Int]` with
    /// `type Rec[X] = X match { case Int => Rec[X] }` for an unused parameter, refuses no program.
    pub fn warn_matches_no_case(&mut self, roots: &[TNodeId]) {
        let budgets = self.u.budgets;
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
                let (parents, constr) = match *self.tpd.tree(t) {
                    T::Template { constr, parents, .. } => (self.tpd.items(parents).to_vec(), Some(constr)),
                    _ => (Vec::new(), None),
                };
                let children = self.in_typing_order(t);
                todo.extend(children.into_iter().rev().map(|c| match constr {
                    Some(constr) if parents.contains(&c) => (c, Some(self.tpd.span(constr)), false),
                    _ => (c, owner, false),
                }));
            }
        }
        self.u.budgets.restore_refusals(&budgets);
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
    /// matches none of their cases, or whose reduction reaches such a match type, and adds them
    /// and the match types reached to `seen`.
    fn warn_no_match_parts(&mut self, tpe: TypeId, at: Option<Span>, seen: &mut FxHashSet<TypeId>) {
        for part in self.applied_parts(tpe) {
            if !seen.insert(part) {
                continue;
            }
            let Some(part) = self.no_match_reached(part).filter(|&p| p == part || seen.insert(p)) else {
                continue;
            };
            let Some(at) = at else { continue };
            if let Some(text) = self.no_matches_text(part) {
                let id = MessageId { code: ErrorMessageId::MatchTypeNoCases, kind: "Type", explained: false };
                self.warning_at(Span::at(at.point()), Message { text, id: Some(id) });
            }
        }
    }

    /// The applied types and match types among the parts of `tpe`, outermost first; a match type
    /// that reduces is followed by the parts of its reduction instead of its own, as dotty
    /// reduces it before it could reach a later case.
    fn applied_parts(&mut self, tpe: TypeId) -> Vec<TypeId> {
        let (mut parts, mut todo) = (Vec::new(), vec![tpe]);
        while let Some(x) = todo.pop() {
            let kind = self.u.ty(x);
            let is_match = matches!(kind, Type::Match { .. });
            if is_match || matches!(kind, Type::Applied(..)) {
                parts.push(x);
            }
            let reduced = if is_match { self.u.try_normalize(x).filter(|&r| r != x) } else { None };
            if let Some(reduced) = reduced {
                todo.push(reduced);
                continue;
            }
            let start = todo.len();
            todo.extend(self.u.parts(x));
            todo[start..].reverse();
        }
        parts
    }

    /// Determines `t` if it is a closed match type whose selector matches none of its cases, else
    /// such a match type its reduction reaches, as `Tuple.Elem[EmptyTuple, 3]` from
    /// `Tuple.Elem[(Int, Int), 5]`.
    fn no_match_reached(&mut self, t: TypeId) -> Option<TypeId> {
        if !self.is_closed_match(t) {
            return None;
        }
        if self.u.matches_no_case(t) {
            return Some(t);
        }
        let reduced = self.u.try_normalize(t).filter(|&r| r != t)?;
        self.applied_parts(reduced).into_iter().find(|&p| self.matches_no_case(p))
    }

    /// `Match type reduction failed since selector S …` for match type `t` (dotty's
    /// `MatchTypeTrace.noMatchesText`), a part dotty's message shows otherwise as `show_user`
    /// shows it.
    fn no_matches_text(&mut self, t: TypeId) -> Option<String> {
        let m = self.u.underlying_match(t)?;
        let Type::Match { scrutinee, cases, .. } = *self.u.ty(m) else { return None };
        let scrut = self.plain_text_with(scrutinee, true).unwrap_or_else(|| self.u.show_user(scrutinee));
        let cases = self.u.types_of(cases).to_vec();
        let cases: Vec<String> = cases
            .into_iter()
            .map(|c| self.case_text(c).unwrap_or_else(|| self.u.show_match_case(c)))
            .collect();
        Some(format!(
            "Match type reduction failed since selector {scrut}\nmatches none of the cases\n\n    {}",
            cases.join("\n    ")
        ))
    }
}
