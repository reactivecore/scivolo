// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//! Instantiating the type variables of a type that does not fit as it is (dotty's
//! `canDefineFurther` with `ForceDegree.failBottom`).

use super::Typer;
use tasty::{NOTHING, TypeId, TypeVars, VarId};

impl Typer<'_> {
    /// Whether `tpe` conforms to `pt` once the type variables in `tpe` are instantiated; the
    /// constraint is kept only if it does.
    pub fn defined_further(&mut self, tpe: TypeId, pt: TypeId) -> bool {
        let mark = self.constraint.mark();
        let ok = self.defined_fail_bottom(tpe).is_some_and(|t| self.conforms(t, pt));
        if !ok {
            self.constraint.rollback(mark);
        }
        ok
    }

    /// `t` with its type variables instantiated, `None` with the constraint as it was if it has
    /// none, one is instantiated to `Nothing`, or one has neither a direction nor a lower bound and
    /// occurs other than contravariantly (`instDecision` with `IfBottom.fail`), as `T` in
    /// `Array[T]` of `def f[T <: AnyVal](x: Array[T])`.
    pub fn defined_fail_bottom(&mut self, t: TypeId) -> Option<TypeId> {
        let zonked = self.zonk(t);
        let mut open: Vec<VarId> = Vec::new();
        self.u.for_each_part(zonked, &mut |u, part| {
            if let Some(v) = u.var(part)
                && !open.contains(&v)
            {
                open.push(v);
            }
        });
        let variances = self.types().occurrence_variances(zonked);
        let fails = |t: &mut Self, v: VarId| {
            let lo = t.constraint.bounds(v).0;
            let variance = variances.get(&v.0).copied().unwrap_or(0);
            variance >= 0 && !t.constraint.has_lower_bound(v, lo) && t.constraint.direction(t.u, v) == 0
        };
        if open.is_empty() || open.iter().any(|&v| fails(self, v)) {
            return None;
        }
        let mark = self.constraint.mark();
        let defined = self.fully_defined_as(t, true).ok();
        let nothing = self.u.defn().nothing;
        let bottom = open.iter().any(|&v| {
            let instance = self.constraint.instance(v).map(|i| self.zonk(i));
            instance.is_some_and(|i| i == NOTHING || self.u.class_symbol(i) == Some(nothing))
        });
        if defined.is_none() || bottom {
            self.constraint.rollback(mark);
            return None;
        }
        defined
    }
}
