// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala

use super::type_ops::TypeOps;
use tasty::{Type, TypeId};

impl TypeOps<'_> {
    /// Makes the top-level unions of `t` hard, also inside intersections, refinements and type
    /// lambda results (dotty's `hardenUnions`).
    pub fn harden_unions(&mut self, t: TypeId) -> TypeId {
        let widened = self.widened(t);
        match *self.u.ty(widened) {
            Type::And(a, b) => {
                let (ha, hb) = (self.harden_unions(a), self.harden_unions(b));
                self.u.intern_type(Type::And(ha, hb))
            }
            Type::Refined(parent, name, info) => {
                let hard = self.harden_unions(parent);
                self.u.intern_type(Type::Refined(hard, name, info))
            }
            Type::Rec(binder, parent) => {
                let hard = self.harden_unions(parent);
                self.u.intern_type(Type::Rec(binder, hard))
            }
            Type::Lambda { binder, params, result } => {
                let hard = self.harden_unions(result);
                self.u.intern_type(Type::Lambda { binder, params, result: hard })
            }
            Type::Or(a, b, _) => {
                let (ha, hb) = (self.harden_unions(a), self.harden_unions(b));
                self.u.intern_type(Type::Or(ha, hb, false))
            }
            Type::Flexible(hi) => {
                let hard = self.harden_unions(hi);
                self.u.flexible(hard)
            }
            _ => t,
        }
    }
}
