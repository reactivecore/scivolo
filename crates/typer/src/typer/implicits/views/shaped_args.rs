// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Members the shapes of function arguments exclude (dotty's `WrongNumberOfParameters`).

use super::super::super::Typer;
use super::super::super::overloads::{formal_of_arg, formal_takes_tuple, unknown_param_function};
use crate::ctx::Ctx;
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// Checks whether the shapes of the function arguments of `proto` exclude all of `syms`, members
    /// of `prefix`, as `(a, b) => a` excludes `def map[P](f: Path[T] => P)`, and no lone member
    /// untuples the argument.
    pub fn excluded_by_shapes(
        &mut self,
        (prefix, syms): (TypeId, &[SymbolId]),
        proto: usize,
        ctx: Ctx,
    ) -> bool {
        let reported = self.diags.items.len();
        let excluded = self.shapes_exclude(syms, prefix, proto, ctx).unwrap_or(false)
            && !self.untupled_fits(syms, prefix, proto, ctx);
        self.retract_diags(reported);
        excluded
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
