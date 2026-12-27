// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The super type of a type reference with opaque types seen through.

use super::{Fallible, unsupported};
use crate::host::Host;
use tasty::tags::OPAQUE;
use tasty::{Kind, Type, TypeId};

impl Host {
    /// Determines `TypeRef.translucentSuperType` of `t`: the right-hand side of an opaque type or
    /// alias, the upper bound of an abstract type, as seen from its prefix, a type lambda for a
    /// type with parameters; refused for a class, whose `ClassInfo` dotty gives, and as
    /// `completed` refuses.
    pub fn translucent_super_type(&mut self, t: TypeId) -> Fallible<TypeId> {
        let (prefix, s) = match *self.u.ty(t) {
            Type::Sym(p, s) => (p, Some(s)),
            Type::TypeRef(p, _) => (Some(p), self.u.resolve_ref(t)),
            _ => (None, None),
        };
        let s = s.filter(|&s| matches!(self.u.symbol(s).kind, Kind::Type | Kind::TypeParam));
        let s = s.ok_or("TypeRef.translucentSuperType of a class")?;
        self.completed(s)?;

        if self.u.symbol(s).flags.has(OPAQUE) {
            let rhs = self.u.opaque_rhs(s).ok_or("TypeRef.translucentSuperType of an unread opaque type")?;
            let rhs = self.as_dotty_info(s, rhs);
            return Ok(match (prefix, self.u.symbol(s).owner) {
                (Some(p), Some(owner)) => self.u.as_seen_from(rhs, p, owner),
                _ => rhs,
            });
        }

        let info = self.u.named_info(prefix, s);
        let info = self.as_dotty_info(s, info);
        Ok(match *self.u.ty(info) {
            Type::Alias(a) | Type::Bounds(_, a) => a,
            Type::Lambda { binder, params, result } => match *self.u.ty(result) {
                Type::Alias(result) | Type::Bounds(_, result) => {
                    self.u.intern_type(Type::Lambda { binder, params, result })
                }
                _ => info,
            },
            Type::Other(_) => return unsupported("TypeRef.translucentSuperType of an unread type"),
            _ => info,
        })
    }
}
