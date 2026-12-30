// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! A selection whose members the shapes of its function arguments exclude, retried on the
//! qualifier (dotty's `tryWithImplicitOnQualifier` after the member's application fails with
//! `WrongNumberOfParameters`).

use super::super::super::overloads::{formal_of_arg, formal_takes_tuple, unknown_param_function};
use super::super::super::{Pt, Typer};
use super::inner_errors::errs_inside;
use super::qualifier::QualifierView;
use super::{Goal, Viewed};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::Tree;
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// Decides how selection `qual.name` is retried when the shapes of the function arguments of
    /// `pt` exclude all of `syms`, its members as seen from `prefix`, as `q.map((a, b) => a)` or
    /// `q.map { (a, b) => a }` for `def map[P](f: Path[T] => P)` beside an extension `map` of a
    /// two-parameter function in the companion of `q`'s class: as a call of an extension method
    /// in scope that takes `qual`, else through an implicit value's or companion's extension
    /// method, else on `qual` converted; `None` for a constructor, arguments typed before, a
    /// call not tried again (`is_call_retried`), no
    /// function literal argument with parameters of unknown types (a case lambda takes the
    /// arity of the expected function, dotty's `makeCaseLambda`), shapes that leave a member, a
    /// lone member that untuples the argument, an argument with an error inside when its
    /// parameters take an error type (`errs_inside`), or no view.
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
            || !self.is_call_retried((prefix, syms), proto)
            || !self.protos[proto].args.iter().any(|&a| function_literal(self, a))
        {
            return None;
        }
        let reported = self.diags.items.len();
        let excluded = self.shapes_exclude(syms, prefix, proto, ctx).unwrap_or(false)
            && !self.untupled_fits(syms, prefix, proto, ctx);
        self.retract_diags(reported);
        if !excluded
            || (self.protos[proto].args.iter())
                .any(|&a| unknown_param_function(self, a).is_some_and(|f| errs_inside(self, f)))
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
    /// `typedFunctionValue` types the lambda as `(a1, …, aN) => e` instead of failing), or that
    /// takes a function or single abstract method type of one tuple where it passes `(a, b) => e`
    /// (`formal_takes_tuple`), also by name or for a repeated parameter.
    fn untupled_fits(&mut self, syms: &[SymbolId], prefix: TypeId, proto: usize, ctx: Ctx) -> bool {
        let &[sym] = syms else { return false };
        let args = self.protos[proto].args.clone();
        args.iter().enumerate().any(|(i, &a)| {
            let Some(f) = unknown_param_function(self, a) else { return false };
            let Some(formal) = formal_of_arg(self, (sym, prefix), &args, i) else { return false };
            self.untuples_to(f, formal) || formal_takes_tuple(self, f, (sym, formal), ctx).unwrap_or(false)
        })
    }
}
