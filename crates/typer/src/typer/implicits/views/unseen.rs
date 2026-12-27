// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Views that fit only by relations of types unseen from where they are defined, which are not
//! eligible (`fits_by_unseen_relations`).

use super::super::super::{Refusal, Typer};
use super::super::as_good::relaxed_conforms;
use super::super::candidates::Candidate;
use super::super::misfits::OTHER_TYPE;
use super::{Goal, ViewSearch};
use crate::tpd::TNodeId;
use tasty::{SymbolId, TypeId};

impl ViewSearch<'_> {
    /// Tells whether conversion `c` from `param` to `result`, the type variables taken as
    /// wildcards, takes the tree to the goal only by what a method body around it knows and the
    /// scope of `c` does not.
    pub fn is_unseen_view(&self, t: &mut Typer<'_>, c: SymbolId, (param, result): (TypeId, TypeId)) -> bool {
        let arg = t.tpd.tpe(self.tree);
        t.fits_by_unseen_relations(c, |t| {
            t.unconstrained(|t| {
                let mut ops = t.types();
                let (param, result) = (ops.wild_approx(param), ops.wild_approx(result));
                let to_goal = match self.goal {
                    Goal::Conform(pt) => {
                        let pt = ops.wild_approx(pt);
                        ops.u.method(result).is_some() || relaxed_conforms(&mut ops, result, pt)
                    }
                    _ => true,
                };
                to_goal && relaxed_conforms(&mut ops, arg, param)
            })
        })
    }

    /// Gives the container of extension method `name` that candidate `c` is for the tree as
    /// receiver (`fitting_container`), unless it fits only by relations of types unseen from `c`.
    pub fn try_extension(&self, t: &mut Typer<'_>, c: Candidate, name: &str) -> Result<TNodeId, Refusal> {
        let fits = |t: &mut Typer<'_>| t.speculatively(|t| self.fitting_container(t, c, name)).0.is_ok();
        match t.fits_by_unseen_relations(c.sym, fits) {
            true => Err(OTHER_TYPE),
            false => self.fitting_container(t, c, name),
        }
    }
}
