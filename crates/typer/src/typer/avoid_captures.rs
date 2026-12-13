// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala

use super::type_ops::TypeOps;
use tasty::approx::{self, Approx};
use tasty::{ANY, NOTHING, SymbolId, TypeId, Universe};

impl TypeOps<'_> {
    /// Approximates the body type `t` of a match type case such as `case List[x] => Option[x]` by
    /// a supertype that no longer mentions the bound type variables `captures`: each variable by
    /// its upper bound where it occurs covariantly, its lower bound where contravariantly, and a
    /// wildcard of both as an invariant type argument (dotty's `TypeOps.avoid` of
    /// `bindTypeSymbols`).
    pub fn avoid_captures(&mut self, t: TypeId, captures: &[SymbolId]) -> TypeId {
        match self.refers_to(t, captures) {
            true => avoided(self.u, t, captures, 1).hi(),
            false => t,
        }
    }
}

fn avoided(u: &mut Universe, t: TypeId, captures: &[SymbolId], v: i8) -> Approx {
    if let Some(s) = u.sym_of(t).filter(|s| captures.contains(s)) {
        let info = u.info(s);
        let (lo, hi) = u.bounds(info).unwrap_or((NOTHING, ANY));
        return approx::range(u, Approx::Exact(lo), Approx::Exact(hi), v);
    }
    approx::map_over(u, t, v, &mut |u, part, v| avoided(u, part, captures, v))
}
