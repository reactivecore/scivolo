// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! A selection whose members the shapes of its function arguments exclude, retried on the
//! qualifier (dotty's `tryWithImplicitOnQualifier` after the member's application fails with
//! `WrongNumberOfParameters`).

use super::super::super::overloads::{formal_at, unblocked_all, unknown_param_function};
use super::super::super::{Pt, Typer};
use super::inner_errors::errs_inside;
use super::qualifier::QualifierView;
use super::{Goal, Viewed};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::{NodeId, Tree};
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
        let excluded = self.shapes_exclude(syms, prefix, proto, ctx).unwrap_or(false);
        self.retract_diags(reported);
        if !excluded
            || self.untupled_case_fits(syms, prefix, proto)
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
    /// takes a function of one tuple where it passes `(a, b) => e`, as `PartialFunction[(A, B), C]`.
    fn untupled_case_fits(&mut self, syms: &[SymbolId], prefix: TypeId, proto: usize) -> bool {
        let &[sym] = syms else { return false };
        let args = self.protos[proto].args.clone();
        args.iter().enumerate().any(|(i, &a)| {
            let f = unblocked_all(self.ast, a);
            formal_at(self, sym, i, Some(prefix))
                .is_some_and(|p| self.untuples_to(f, p) || takes_tupled(self, f, p))
        })
    }
}

/// Checks whether `f` is a function of N > 1 parameters and `p` a single abstract method type
/// whose method takes a tuple of N elements (dotty's `ptIsCorrectProduct`).
fn takes_tupled(t: &mut Typer, f: NodeId, p: TypeId) -> bool {
    let Tree::Function { args, .. } = *t.ast.tree(f) else { return false };
    let n = t.ast.items(args).len();
    let Ok(Some(sam)) = t.sam_shape(p, 1) else { return false };
    let param = t.zonk(sam.params[0]);
    let param = t.u.dealias(param);
    n > 1
        && t.u.applied(param).map(|(c, elems)| (c, elems.len())).is_some_and(|(tycon, elems)| {
            elems == n && t.u.is_class_named(tycon, &format!("{}{n}", crate::defn::TUPLE))
        })
}
