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
        let defined = self.constraining(|t| t.defined_fail_bottom(tpe).filter(|&d| t.conforms(d, pt)));
        defined.is_some()
    }

    /// Tells whether `tpe` may conform to `pt` for some instances of the type variables of both, as
    /// `ArrowAssoc[?A]` never does to `?B & Short`.
    pub fn may_be_defined_further(&mut self, tpe: TypeId, pt: TypeId) -> bool {
        self.unconstrained(|t| {
            let pt = t.types().wild_approx(pt);
            t.u.may_be_subtype_in(tpe, pt, &mut t.constraint)
        })
    }

    /// Tells whether `tpe` conforms to `pt` once the type variables in `tpe` are instantiated or, if
    /// that cannot be done or does not do, then those in `pt`; the constraint is kept only if it
    /// does. `[A >: Int] => N[A]` does not fit `N[?p.St]` for `St = Int | Boolean`: `A` is `Int`
    /// (dotty's `recover` in `adaptToSubType`).
    pub fn either_defined_further(&mut self, tpe: TypeId, pt: TypeId) -> bool {
        let fits = self.constraining(|t| {
            let defined = t.defined_fail_bottom(tpe).unwrap_or(tpe);
            if defined != tpe && t.conforms_or_undo(defined, pt) {
                return Some(());
            }
            let pt = t.defined_fail_bottom(pt)?;
            t.conforms(defined, pt).then_some(())
        });
        fits.is_some()
    }

    /// `t` with its type variables instantiated, `None` with the constraint as it was if it has
    /// none, one is instantiated to `Nothing`, or one, also of the instance of another, has neither
    /// a direction nor a lower bound and occurs other than contravariantly (`instDecision` with
    /// `IfBottom.fail`), as `T` in `Array[T]` of `def f[T <: AnyVal](x: Array[T])` and `C` of `A`
    /// for `A <: Setter[Int, C]`.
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
        if open.is_empty() {
            return None;
        }
        self.constraining(|typer| {
            let defined = typer.fully_defined_fail_bottom(t)?;
            let nothing = typer.u.defn().nothing;
            let bottom = open.iter().any(|&v| {
                let instance = typer.constraint.instance(v).map(|i| typer.zonk(i));
                instance.is_some_and(|i| i == NOTHING || typer.u.class_symbol(i) == Some(nothing))
            });
            (!bottom).then_some(defined)
        })
    }
}
