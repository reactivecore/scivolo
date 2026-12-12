//! Which classes may conform to an expected type that is not a class type, decided by its
//! structure while no GADT bound is in force.

use super::super::super::type_ops::TypeOps;
use tasty::{Kind, SymbolId, Type, TypeId};

impl TypeOps<'_> {
    /// Tells whether class `r` may conform to `t` while no GADT bound is in force, as the result
    /// of an implicit view: if it derives from the class of a class type, from both operands of an
    /// intersection or from one of a union, from the parent of a refinement; never to a type that
    /// `admits_no_class`. `None` where `t` is made of other types, as a match type.
    pub fn class_may_conform(&mut self, r: SymbolId, t: TypeId) -> Option<bool> {
        let t = self.u.dealias(t);
        if let Some(c) = self.direct_class(t) {
            return Some(self.u.derives_from(r, c));
        }
        if self.admits_no_class(t) {
            return Some(false);
        }
        match *self.u.ty(t) {
            Type::And(a, b) => Some(self.class_may_conform(r, a)? && self.class_may_conform(r, b)?),
            Type::Or(a, b, _) => Some(self.class_may_conform(r, a)? || self.class_may_conform(r, b)?),
            Type::Refined(p, ..) | Type::Annotated(p, _) | Type::Rec(_, p) => self.class_may_conform(r, p),
            _ => {
                let rhs = self.opaque_rhs_of(t)?;
                self.class_may_conform(r, rhs)
            }
        }
    }

    /// Finds the right-hand side of the opaque type without parameters `t` refers to: inside the
    /// opaque's scope or outside, a class conforms to the opaque type only if it conforms to the
    /// right-hand side, and the opaque type to a class type only if the right-hand side does.
    pub fn opaque_rhs_of(&mut self, t: TypeId) -> Option<TypeId> {
        let s = match *self.u.ty(t) {
            Type::Sym(_, s) => s,
            Type::TypeRef(p, n) => self.u.resolve(p, n, true)?,
            _ => return None,
        };
        let rhs = self.u.symbol(s).is_opaque().then(|| self.u.opaque_rhs(s))??;
        (!matches!(self.u.ty(rhs), Type::Lambda { .. })).then_some(rhs)
    }

    /// Adds the classes of the class types `t` is made of, as `class_may_conform` reads it, to
    /// `out`; false where `t` is made of other types.
    pub fn target_classes(&mut self, t: TypeId, out: &mut Vec<SymbolId>) -> bool {
        let t = self.u.dealias(t);
        if let Some(c) = self.direct_class(t) {
            out.push(c);
            return true;
        }
        if self.admits_no_class(t) {
            return true;
        }
        match *self.u.ty(t) {
            Type::And(a, b) | Type::Or(a, b, _) => self.target_classes(a, out) && self.target_classes(b, out),
            Type::Refined(p, ..) | Type::Annotated(p, _) | Type::Rec(_, p) => self.target_classes(p, out),
            _ => false,
        }
    }

    /// Tells whether no class type but `Nothing` or `Null` conforms to `t` while no GADT bound is in
    /// force: a type parameter or abstract type whose lower bound is `Nothing` or such a type,
    /// applied or not, as `T` in `def f[T]: T`; a singleton or constant type; an intersection with
    /// such an operand; a union of such types; a refinement of such a type.
    pub fn admits_no_class(&mut self, t: TypeId) -> bool {
        let t = self.u.dealias(t);
        if self.u.is_singleton(t) {
            return true;
        }
        match *self.u.ty(t) {
            Type::And(a, b) => self.admits_no_class(a) || self.admits_no_class(b),
            Type::Or(a, b, _) => self.admits_no_class(a) && self.admits_no_class(b),
            Type::Refined(p, ..) | Type::Annotated(p, _) | Type::Rec(_, p) => self.admits_no_class(p),
            Type::Applied(tycon, _) => self.abstract_below_nothing(tycon),
            _ => self.abstract_below_nothing(t),
        }
    }

    /// Whether `t` refers to a type parameter or abstract type whose lower bound is `Nothing` or a
    /// type `admits_no_class`.
    fn abstract_below_nothing(&mut self, t: TypeId) -> bool {
        let s = match *self.u.ty(t) {
            Type::Sym(_, s) => s,
            Type::TypeRef(p, n) => {
                let Some(s) = self.u.resolve(p, n, true) else { return false };
                s
            }
            _ => return false,
        };
        if !matches!(self.u.symbol(s).kind, Kind::TypeParam | Kind::Type) {
            return false;
        }
        let info = self.u.info(s);
        let Type::Bounds(lo, _) = *self.u.ty(info) else { return false };
        let nothing = self.u.defn().nothing;
        self.direct_class(lo) == Some(nothing) || lo != t && self.admits_no_class(lo)
    }
}
