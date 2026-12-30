// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The upper bound that stands for an uninstantiated type variable in an expected type.

use super::Typer;
use super::context_functions::MAX_NESTING;
use tasty::{Type, TypeId, TypeVars};

impl Typer<'_> {
    /// `t`, or the upper bound of the uninstantiated type variable it is, transitively, also that of
    /// a variable among the bounds, as `V` of `A <: AnyRef & V` (dotty's `underlyingApplied`, and
    /// `decomposeProtoFunction` for a `TypeParamRef`).
    pub fn var_upper(&mut self, t: TypeId) -> TypeId {
        let mut t = self.zonk(t);
        for _ in 0..MAX_NESTING {
            let Some(v) = self.u.var(t) else { break };
            let hi = self.constraint.bounds(v).1;
            t = self.with_upper_parts(hi, MAX_NESTING);
            t = self.zonk(t);
        }
        t
    }

    /// Upper bound `hi` with each variable `V` of its intersection `B & V` as its instance or upper
    /// bound, through at most `depth` intersections and variables (dotty's `bounds`, to which the
    /// bounds of the variables above are propagated).
    fn with_upper_parts(&mut self, hi: TypeId, depth: u32) -> TypeId {
        let Type::And(a, b) = *self.u.ty(hi) else { return hi };
        let Some(depth) = depth.checked_sub(1) else { return hi };
        if !self.u.has_var(hi) {
            return hi;
        }
        let [a, b] = [a, b].map(|part| {
            let part = self.zonk(part);
            let upper = self.u.var(part).map_or(part, |v| self.constraint.bounds(v).1);
            let upper = self.zonk(upper);
            self.with_upper_parts(upper, depth)
        });
        self.u.glb(a, b)
    }
}
