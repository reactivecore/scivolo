// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala

use super::Typer;
use tasty::TypeId;

impl Typer<'_> {
    /// Whether term refinement `name` of type `info` overloads a member: `parent` has a term
    /// member of that name, or `others`, the types of the refinements of that name beside it, has
    /// one with other erased parameters, as `{ def o(x: Int): Int }` of a class with
    /// `def o(x: Int)` and `def o(x: String)` (dotty's `member.isOverloaded` check of
    /// `typedRefinedTypeTree`).
    pub fn overloads_in_refinement(
        &mut self,
        parent: TypeId,
        (name, info): (&str, TypeId),
        others: &[TypeId],
    ) -> bool {
        let params = |u: &mut tasty::Universe, info, scala2| {
            u.info_signature(info, scala2).map_or_else(Vec::new, |(params, _)| params)
        };
        let want = params(self.u, info, false);
        if others.iter().any(|&other| params(self.u, other, false) != want) {
            return true;
        }
        let terms = self.refinable_terms(parent, name);
        terms.into_iter().any(|m| {
            self.complete(m);
            let (have, scala2) = (self.u.member_info(parent, m), self.u.erased_as_scala2(m));
            params(self.u, have, scala2) != want
        })
    }
}
