// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! Comparisons that take type parameters to fit any type (dotty's `Mode.TypevarsMissContext`).

use super::{Cmp, TypeVars};
use crate::Universe;
use crate::types::{Type, TypeId, VarId};

impl Universe {
    /// Tells whether `a` may be a subtype of `b` for some choice of the type parameters in them, as
    /// the eligibility of an implicit asks: the parameter of a type lambda conforms to and from every
    /// type, so `List` fits `[X] =>> List[Int]`, and so does the `F` of `F[A]`, a type variable, which
    /// the comparison does not constrain (dotty's `assumedTrue`). A failed comparison leaves `vars`
    /// as it was.
    pub fn may_be_subtype_in(&mut self, a: TypeId, b: TypeId, vars: &mut dyn TypeVars) -> bool {
        let mark = vars.mark();
        let mut c = Cmp::new(self, vars);
        c.assumes_params = true;
        let result = c.recur(a, b);
        drop(c);
        if !result {
            vars.rollback(mark);
        }
        result
    }
}

impl Cmp<'_> {
    /// Tells whether `t` is a type parameter the comparison takes to fit any type, not the parameter
    /// of a method.
    pub fn is_assumed_param(&self, t: TypeId) -> bool {
        self.assumes_params
            && matches!(*self.u.ty(t), Type::Param(binder, _) if !self.compared_methods.contains(&binder))
    }

    /// Tells whether the comparison takes type constructor variable `v` to fit constructor `tycon`:
    /// any whose parameters have the variances `v` declares.
    pub fn is_assumed_constructor(&mut self, v: VarId, tycon: TypeId) -> bool {
        if !self.assumes_params {
            return false;
        }
        let (_, hi) = self.vars.bounds(v);
        let Some(binder) = self.u.lambda(hi).map(|l| l.binder) else { return true };
        let tycon = self.eta_expand(tycon).unwrap_or(tycon);
        self.variances_conform(tycon, hi, binder)
    }
}
