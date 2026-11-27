// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! A selection whose members the shapes of its function arguments exclude, retried on the
//! qualifier (dotty's `tryWithImplicitOnQualifier` after the member's application fails with
//! `WrongNumberOfParameters`).

use super::super::super::overloads::{formal_at, unblocked_all, unknown_param_function};
use super::super::super::{Pt, Typer};
use super::qualifier::QualifierView;
use super::{Goal, Viewed};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::{TName, Tree};
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// Decides how selection `qual.name` is retried when the shapes of the function arguments of
    /// `pt` exclude all of `syms`, its members as seen from `prefix`, as `q.map((a, b) => a)` or
    /// `q.map { (a, b) => a }` for `def map[P](f: Path[T] => P)` beside an extension `map` of a
    /// two-parameter function in the companion of `q`'s class: as a call of an extension method
    /// in scope that takes `qual`, else through an implicit value's or companion's extension
    /// method, else on `qual` converted; `None` for a constructor, arguments typed before, no
    /// function literal argument with parameters of unknown types (a case lambda takes the
    /// arity of the expected function, dotty's `makeCaseLambda`), shapes that leave a member, a
    /// lone member that untuples the argument, an argument that uses its parameters inside, or
    /// no view.
    pub fn shaped_args_view(
        &mut self,
        qual: TNodeId,
        (prefix, syms): (TypeId, &[SymbolId]),
        name: &str,
        pt: Pt,
        ctx: Ctx,
    ) -> Option<QualifierView> {
        let Pt::Fun(proto) = pt else { return None };
        let function_literal = |t: &Self, a| {
            unknown_param_function(t, a).is_some_and(|f| matches!(t.ast.tree(f), Tree::Function { .. }))
        };
        if name == nme::CONSTRUCTOR
            || self.protos[proto].typed.is_some()
            || !self.protos[proto].args.iter().any(|&a| function_literal(self, a))
        {
            return None;
        }
        if !self.shapes_exclude(syms, prefix, proto, ctx).unwrap_or(false)
            || self.untupled_case_fits(syms, prefix, proto)
            || self.param_used_inside(proto)
        {
            return None;
        }

        if self.extension_visible(name, ctx) && !self.extensions_reject(qual, name, Pt::Any, ctx) {
            return Some(QualifierView::Extension);
        }
        match self.viewed(qual, Goal::Member(name), ctx) {
            Ok(Some(Viewed::Extension(c))) => Some(QualifierView::Implicit(c)),
            Ok(Some(Viewed::Converted(q))) => Some(QualifierView::Converted(q)),
            _ => None,
        }
    }

    /// Checks whether `syms` is one member that takes, where `proto` passes a lambda
    /// `x$1 => x$1 match { case (a1, …, aN) => e }`, a function of N parameters, as
    /// `for (a, b) <- xs.lazyZip(ys) do f(a, b)` calls `LazyZip2.foreach(f: (A, B) => U)` (dotty's
    /// `typedFunctionValue` types the lambda as `(a1, …, aN) => e` instead of failing).
    fn untupled_case_fits(&mut self, syms: &[SymbolId], prefix: TypeId, proto: usize) -> bool {
        let &[sym] = syms else { return false };
        let args = self.protos[proto].args.clone();
        args.iter().enumerate().any(|(i, &a)| {
            let f = unblocked_all(self.ast, a);
            formal_at(self, sym, i, Some(prefix)).is_some_and(|p| self.untuples_to(f, p))
        })
    }

    /// Checks whether a function argument of `proto` without parameter types uses a parameter
    /// inside its body, as `x => x match { case (a, b, c) => a }`: typed against a function of
    /// another arity, the argument has an error inside, and dotty's `tryWithImplicitOnQualifier`
    /// retries no view (`hasErrorArg`, `hasInnerErrors`).
    fn param_used_inside(&self, proto: usize) -> bool {
        self.protos[proto].args.iter().any(|&a| {
            let Some(f) = unknown_param_function(self, a) else { return false };
            let Tree::Function { args, body, .. } = *self.ast.tree(f) else { return false };
            let names: Vec<TName> = (self.ast.items(args).iter())
                .filter_map(|&p| match *self.ast.tree(p) {
                    Tree::ValDef { name, .. } => Some(name),
                    _ => None,
                })
                .collect();
            self.ast.exists_subtree(body, &|ast, n| {
                n != body && matches!(*ast.tree(n), Tree::Ident { name } if names.contains(&name))
            })
        })
    }
}
