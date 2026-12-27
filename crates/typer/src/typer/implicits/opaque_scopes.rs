// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Implicits that fit only by the alias of an opaque type, from outside its scope.

use super::super::Typer;
use super::candidates::Candidate;
use super::contextual::Eligible;
use tasty::SymbolId;

impl<'a> Typer<'a> {
    /// Tells whether `owner` is in a class or object with opaque types of the unit.
    pub fn within_opaques(&self, owner: SymbolId) -> bool {
        std::iter::successors(Some(owner), |&o| self.u.symbol(o).owner).any(|o| self.u.has_opaques(o))
    }

    /// Keeps candidate `c`, which the context of owner `scope` makes visible or, without one, the
    /// implicit scope of the type searched, unless `eligible` accepts it only where the search is
    /// and not in that context (dotty's `irefCtx`): a `given TC[Int]` outside `object o { opaque
    /// type T = Int }` does not fit `TC[o.T]` inside. It fits `TC[T]`: through the `this` of `o`
    /// the alias is seen everywhere.
    pub fn eligible_in_scope(
        &mut self,
        c: Candidate,
        scope: Option<SymbolId>,
        eligible: &mut Eligible<'_, 'a>,
    ) -> bool {
        if !eligible(self, c) {
            return true;
        }
        let site = self.u.set_comparison_owner(scope);
        let through_this = self.u.set_opaques_seen_through_this(true);
        let fits = eligible(self, c);
        self.u.set_opaques_seen_through_this(through_this);
        self.u.set_comparison_owner(site);
        fits
    }
}
