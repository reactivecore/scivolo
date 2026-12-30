// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Which types refer to one value (dotty's `Type.isStable`).

use super::Cmp;
use crate::Kind;
use crate::types::{Type, TypeId};

impl Cmp<'_> {
    /// Whether `t` is a path or a constant; a variable or by-name parameter by its type.
    pub fn is_stable(&mut self, t: TypeId) -> bool {
        match *self.u.ty(t) {
            Type::TermRef(..)
            | Type::This(_)
            | Type::Constant(..)
            | Type::Str(_)
            | Type::RecThis(_)
            | Type::Skolem(..) => true,
            Type::ByName(result) => self.is_stable(result),
            Type::Sym(_, s) if !matches!(self.u.symbol(s).kind, Kind::Val | Kind::Param) => false,
            Type::Sym(_, s) => {
                self.u.is_stable_member(s) || {
                    let info = self.u.info(s);
                    self.is_stable(info)
                }
            }
            _ => false,
        }
    }

    /// Whether singleton `t` is stable: a term it refers to is no variable, no method that is
    /// not stable and no by-name parameter.
    pub fn is_stable_ref(&mut self, t: TypeId) -> bool {
        match self.named(t).and_then(|n| n.sym) {
            Some(s) if self.u.symbol(s).kind.is_term() => !self.is_unstable(s),
            _ => self.is_stable(t),
        }
    }
}
