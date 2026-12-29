// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/HideNonSensicalMessages.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala

use super::Typer;
use super::param_kinds::ParamKind;
use crate::tpd::TNodeId;
use tasty::{Type, TypeId};

impl Typer<'_> {
    /// Reports each of `args`, of types `types`, that has another kind than its parameter of type
    /// constructor `tycon`, as `Array` in `Array[Array]`, `Int` in `Functor[Int]` or `[X] =>> List`
    /// in `H[[X] =>> List]` of `class H[F[G[_]]]`, and gives it the error type, also in `types`: the
    /// type applied stays a `Functor` of an erroneous argument (dotty's `preCheckKind`). Accepts
    /// `Nothing`, any-kinded types and wildcards.
    pub fn report_wrong_kinds(&mut self, tycon: TypeId, args: &[TNodeId], types: &mut [TypeId]) {
        if matches!(self.u.ty(tycon), Type::Annotated(..)) {
            return;
        }
        for (i, (&arg, tpe)) in args.iter().zip(types).enumerate() {
            let t = *tpe;
            let ParamKind::Arity(expected) = self.param_kind(tycon, i) else { continue };
            let any_kinded = self.u.class_symbol(t) == Some(self.u.defn().any_kind);
            if any_kinded || self.is_nothing_arg(t) || self.u.bounds(t).is_some() || self.is_error(arg) {
                continue;
            }
            let bounds = self.declared_param_bounds(tycon, i);
            if self.type_arity(t) != expected || bounds.is_some_and(|b| !self.same_param_kinds(t, b)) {
                if !self.is_of_reported_error(t) {
                    let shown = self.u.show_user(t);
                    let bounds = bounds.map(|b| self.u.show_user(b));
                    let msg = super::errors::wrong_kind_of_type_arg(&shown, bounds.as_deref());
                    self.error_at(self.tpd.span(arg), msg);
                }
                *tpe = self.u.intern_type(Type::Error);
                let node = self.tpd.get_mut(arg);
                (node.tpe, node.sym) = (Some(*tpe), None);
            }
        }
    }

    /// Tells whether a part of `t` is erroneous after an error or refusal was reported, so that dotty
    /// hides a message about `t` (dotty's `HideNonSensicalMessages`), but not from `typeCheckErrors`.
    pub fn is_of_reported_error(&mut self, t: TypeId) -> bool {
        self.checked_code.is_none()
            && (self.diags.has_errors() || self.unsupported.is_some())
            && self.type_parts(t).into_iter().any(|p| *self.u.ty(p) == Type::Error)
    }
}
