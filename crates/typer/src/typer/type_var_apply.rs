// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The type arguments a polymorphic function gets when applied without them: those of `new C[Ts]`
//! or fresh type variables (`constrained` in `adaptNoArgs`).

use super::{Refusal, Typer};
use crate::tpd::{TNodeId, Tree as T};
use tasty::TypeId;

impl Typer<'_> {
    /// `f` applied to type arguments if it is polymorphic, else `f`: a constructor of `new C[Ts]`
    /// to `Ts`, its arguments outside their bounds recorded for the check after typing, any other
    /// method to fresh type variables.
    pub fn with_type_vars(&mut self, f: TNodeId) -> Result<TNodeId, Refusal> {
        let tpe = self.tpd.tpe(f);
        let info = self.method_info(tpe).unwrap_or(tpe);
        let Some(poly) = self.u.poly(info) else { return Ok(f) };
        let n = poly.params.len();
        let span = self.tpd.span(f);
        let (args, trees, fresh) = match self.new_type_args(f) {
            Some((args, at)) => {
                let trees: Vec<TNodeId> = args.iter().map(|&a| self.type_tree(a, at, false)).collect();
                (args, trees, false)
            }
            None => {
                let vars: Vec<TypeId> = (0..n).map(|_| self.constraint.fresh(self.u)).collect();
                let trees = vars.iter().map(|&v| self.type_tree(v, span, true)).collect();
                (vars, trees, true)
            }
        };
        let mut outside = Vec::new();
        let tpe = match fresh {
            true => self.instantiation(f, &args, true, None)?,
            false => self.without_body_relations(|t| t.instantiation(f, &args, false, Some(&mut outside)))?,
        };
        let spans: Vec<_> = trees.iter().map(|&a| self.tpd.span(a)).collect();
        let trees = self.tpd.list(&trees);
        let applied =
            self.tpd.node(T::TypeApply { fun: f, args: trees }, span.to_synthetic(), Some(tpe), None);
        if !outside.is_empty() {
            self.record_out_of_bounds(applied, &args, &spans, outside);
        }
        if fresh {
            self.record_inferred_type_args(applied, f, args);
        }
        Ok(applied)
    }

    /// `f` with each leading type parameter clause instantiated by [`Self::with_type_vars`].
    pub fn with_all_type_vars(&mut self, mut f: TNodeId) -> Result<TNodeId, Refusal> {
        loop {
            let g = self.with_type_vars(f)?;
            if g == f {
                return Ok(f);
            }
            f = g;
        }
    }
}
