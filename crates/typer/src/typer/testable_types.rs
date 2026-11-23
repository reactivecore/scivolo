//! The types a typed pattern can test for.

use super::Typer;
use tasty::{Kind, Type, TypeId};

impl Typer<'_> {
    /// Whether `t` is a class type, possibly applied, without wildcard arguments.
    pub fn is_checkable_class_type(&mut self, t: TypeId) -> bool {
        self.is_class_type(t, false)
    }

    /// Whether a typed pattern can test for `t`: a class, singleton, or their union or intersection.
    pub fn is_testable_type(&mut self, t: TypeId) -> bool {
        let t = self.dealiased(t);
        match *self.u.ty(t) {
            Type::And(a, b) | Type::Or(a, b, _) => self.is_testable_type(a) && self.is_testable_type(b),
            Type::TermRef(..) | Type::This(_) | Type::Constant(..) | Type::Str(_) => true,
            Type::Sym(_, s) if !self.u.symbol(s).kind.is_type() => true,
            _ => self.is_class_type(t, true),
        }
    }

    /// Whether `t` is a class type, possibly applied, with wildcard arguments if `wildcards`.
    pub fn is_class_type(&mut self, t: TypeId, wildcards: bool) -> bool {
        let t = self.dealiased(t);
        let (tycon, args) = self.u.applied(t).map_or((t, Vec::new()), |(tc, args)| (tc, args.to_vec()));
        let sym = match *self.u.ty(tycon) {
            Type::Sym(_, s) => Some(s),
            Type::TypeRef(p, name) => self.u.resolve(p, name, true),
            _ => None,
        };
        let class = sym.is_some_and(|s| self.u.symbol(s).kind == Kind::Class);
        class && (wildcards || args.iter().all(|&a| self.u.bounds(a).is_none()))
    }
}
