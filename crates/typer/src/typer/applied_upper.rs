// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The upper bounds of applied abstract type constructors.

use super::Typer;
use tasty::{Type, TypeId};

impl Typer<'_> {
    /// Finds the upper bound of `t`, an abstract type or type parameter applied to arguments, as
    /// `[A] =>> Any` of `F[Int]` with `F[X] <: [A] =>> Any` (dotty's `AppliedType.superType`).
    pub fn applied_upper(&mut self, t: TypeId) -> Option<TypeId> {
        let (tycon, args) = self.u.applied(t).map(|(tycon, args)| (tycon, args.to_vec()))?;
        if matches!(self.u.ty(tycon), Type::Applied(..)) {
            let hi = self.applied_upper(tycon)?;
            return Some(self.applied_to(hi, args));
        }
        if self.u.sym_of(tycon).is_some_and(|s| self.u.is_class(s)) {
            return None;
        }
        self.u.upper_step(t).filter(|&hi| hi != t)
    }
}
