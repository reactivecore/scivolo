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
    /// the comparison does not constrain (dotty's `assumedTrue`). Holds whenever `is_subtype_in` does:
    /// a comparison that assumed something and failed is repeated without assumptions. A failed
    /// comparison leaves `vars` as it was.
    pub fn may_be_subtype_in(&mut self, a: TypeId, b: TypeId, vars: &mut dyn TypeVars) -> bool {
        let mark = vars.mark();
        let mut c = Cmp::new(self, vars);
        c.assumes_params = true;
        let result = c.recur(a, b);
        let assumed = c.assumed;
        drop(c);
        if result {
            return true;
        }

        vars.rollback(mark);
        assumed && self.is_subtype_in(a, b, vars)
    }
}

impl Cmp<'_> {
    /// Tells whether `t` is a type parameter the comparison takes to fit any type, not the parameter
    /// of a method.
    pub fn is_assumed_param(&mut self, t: TypeId) -> bool {
        let assumed = self.assumes_params
            && matches!(*self.u.ty(t), Type::Param(binder, _) if !self.compared_methods.contains(&binder));
        self.assumed |= assumed;
        assumed
    }

    /// Tells whether the comparison takes type constructor variable `v` to fit constructor `tycon`:
    /// any whose parameters have the variances `v` declares.
    pub fn is_assumed_constructor(&mut self, v: VarId, tycon: TypeId) -> bool {
        if !self.assumes_params {
            return false;
        }
        let (_, hi) = self.vars.bounds(v);
        let assumed = match self.u.lambda(hi).map(|l| l.binder) {
            Some(binder) => {
                let tycon = self.eta_expand(tycon).unwrap_or(tycon);
                self.variances_conform(tycon, hi, binder)
            }
            None => true,
        };
        self.assumed |= assumed;
        assumed
    }

    /// Tells whether the comparison takes a constructor variable to be the same as any constructor.
    pub fn assumes_same_constructor(&mut self) -> bool {
        self.assumed |= self.assumes_params;
        self.assumes_params
    }

    /// Tells whether the comparison takes the wildcards of a value of type `root` as captured: those
    /// of a stable path, or of any type where it takes type parameters to fit any type.
    pub fn has_captures(&mut self, root: TypeId) -> bool {
        let member = match *self.u.ty(root) {
            Type::Sym(_, s) => Some(s),
            Type::TermRef(..) => self.u.resolve_ref(root),
            _ => None,
        };
        let stable = self.is_stable(root) && member.is_none_or(|s| self.u.is_stable_member(s));
        self.assumed |= self.assumes_params && !stable;
        stable || self.assumes_params
    }
}
