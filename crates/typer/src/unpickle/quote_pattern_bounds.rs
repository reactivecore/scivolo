// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/QuotesAndSplices.scala
//! The `@fromAbove` annotations of a quote pattern's type variables, which TASTy does not hold.

use super::{Refusal, Unpickler};
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::quote_type_bindings::type_arg_variances;
use tasty::defn::PATTERNS;
use tasty::{SymbolId, Type};

const NO_FROM_ABOVE: Refusal = "a library without scala.quoted.runtime.Patterns.fromAbove";

impl Unpickler<'_> {
    /// Annotates those of type variables `bindings` that quote pattern body `body` binds in a
    /// contravariant position, as `a` of `'{ $f: (a => b) }`, with `@fromAbove` (dotty's
    /// `extractTypeBindings` of `typedQuotePattern`).
    pub fn annotate_from_above(&mut self, body: TNodeId, bindings: &[TNodeId]) -> Result<(), Refusal> {
        for &binding in bindings {
            let Some(sym) = self.tpd.sym(binding) else { continue };
            if self.bound_variance(body, 1, (binding, sym)) == Some(-1) {
                self.mark_from_above(sym)?;
            }
        }
        Ok(())
    }

    /// Annotates type variable `sym` with `@fromAbove`.
    pub fn mark_from_above(&mut self, sym: SymbolId) -> Result<(), Refusal> {
        let patterns = self.class_symbol(PATTERNS)?;
        let &class = self.u.decls_named(patterns, "fromAbove").first().ok_or(NO_FROM_ABOVE)?;
        self.u.annotate(sym, class);
        Ok(())
    }

    /// Finds the variance of the position in `t`, itself at `variance`, that binds type variable
    /// `sym`: the reference to it at the span of `binding`; `None` for one `type t` defines.
    fn bound_variance(
        &mut self,
        t: TNodeId,
        variance: i8,
        (binding, sym): (TNodeId, SymbolId),
    ) -> Option<i8> {
        let is_reference = self.tpd.get(t).tpe.is_some_and(|tpe| *self.u.ty(tpe) == Type::Sym(None, sym))
            && self.tpd.is_type_tree(t);
        if is_reference && self.tpd.span(t) == self.tpd.span(binding) {
            return Some(variance);
        }

        match *self.tpd.tree(t) {
            T::SplicePattern { .. } => None,
            T::AppliedTypeTree { tpt, args } => {
                let args = self.tpd.items(args).to_vec();
                let variances = type_arg_variances(self.u, self.tpd, tpt, &args);
                let parts = args.into_iter().zip(variances).chain([(tpt, 1)]);
                parts.into_iter().find_map(|(a, v)| self.bound_variance(a, v * variance, (binding, sym)))
            }
            _ => {
                let children = self.tpd.children(t);
                children.iter().find_map(|&c| self.bound_variance(c, variance, (binding, sym)))
            }
        }
    }
}
