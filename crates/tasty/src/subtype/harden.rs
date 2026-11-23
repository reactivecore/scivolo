// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//   compiler/src/dotty/tools/dotc/core/OrderingConstraint.scala
//! A union on the left compared part by part (dotty's `secondTry` for an `OrType`).

use super::Cmp;
use crate::types::{Type, TypeId};

impl Cmp<'_> {
    /// Checks whether both parts `x` and `y` of a union are below `b`; if so and the union is
    /// hard, marks the type variables of `b` hard, so that their instances keep the unions of
    /// their lower bounds.
    pub fn union_below(&mut self, x: TypeId, y: TypeId, soft: bool, b: TypeId) -> bool {
        let res = self.recur(x, b) && self.recur(y, b);
        if res && !soft {
            self.harden_vars(b);
        }
        res
    }

    /// Marks the uninstantiated type variable `t`, or those of the sides of union, intersection
    /// or flexible type `t`, seen through aliases, as hard (dotty's `hardenTypeVars`).
    fn harden_vars(&mut self, t: TypeId) {
        let t = self.u.dealias(t);
        match *self.u.ty(t) {
            Type::Var(v) => self.vars.harden(v),
            Type::And(x, y) | Type::Or(x, y, _) => {
                self.harden_vars(x);
                self.harden_vars(y);
            }
            Type::Flexible(x) => self.harden_vars(x),
            _ => {}
        }
    }
}
