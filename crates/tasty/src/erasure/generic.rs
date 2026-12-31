// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//! Generic array elements (dotty's `isGenericArrayElement`): types no JVM array holds all values
//! of, whose arrays erase to `Object`.

use super::Erased;
use super::special::UNBOUNDED;
use crate::types::{Type, TypeId};
use crate::{Kind, SymbolId, Universe};

/// The kind of JVM array that can hold every value of a type (dotty's `arrayUpperBound`).
#[derive(Clone, PartialEq, Debug)]
enum Holder {
    None,
    Object,
    Prim(Erased),
}

impl Universe {
    /// Whether an array of `t` erases to `Object`: no JVM array holds all its values, as of `x.type`
    /// for `x: T` of a type parameter `T`.
    pub fn is_generic(&mut self, t: TypeId) -> bool {
        match *self.ty(t) {
            Type::Param(..) | Type::Local(..) => true,
            Type::Bounds(_, hi) => self.holder(hi) == Holder::None,
            Type::Annotated(u, _)
            | Type::Flexible(u)
            | Type::Refined(u, _, _)
            | Type::Rec(_, u)
            | Type::Alias(u) => self.is_generic(u),
            Type::And(a, b) => self.is_generic(a) && self.is_generic(b),
            Type::Or(a, b, _) => self.is_generic(a) || self.is_generic(b),
            Type::Match { cases, .. } => {
                let mut holders =
                    (0..self.types_of(cases).len()).map(|i| match self.case_body(self.types_of(cases)[i]) {
                        Some(body) => self.holder(body),
                        None => Holder::None,
                    });
                let first = holders.next();
                first.is_some_and(|h| h == Holder::None || holders.any(|x| x != h))
            }
            Type::Applied(tycon, _) if self.lambda(tycon).is_some() => {
                let reduced = self.beta_reduced(t);
                self.is_generic(reduced)
            }
            Type::Applied(tycon, list) => {
                let args = self.types_of(list).to_vec();
                match self.expand_opaque(tycon, &args).or_else(|| self.expand(tycon, &args)) {
                    Some(alias) if matches!(self.ty(alias), Type::Match { .. }) => {
                        self.holder(alias) == Holder::None
                    }
                    Some(alias) => self.is_generic(alias),
                    None if let Some(alias) = self.overriding_member(tycon) => {
                        let applied = self.intern_type(Type::Applied(alias, list));
                        let reduced = self.dealias_step(applied);
                        self.is_generic(reduced)
                    }
                    None if self.is_abstract(tycon) => match self.expand_upper(tycon, &args) {
                        Some(upper) => self.holder(upper) == Holder::None,
                        None => true,
                    },
                    None => false,
                }
            }
            Type::Sym(..) | Type::TypeRef(..) => match self.referenced(t) {
                _ if let Some(alias) = self.overriding_member(t) => self.is_generic(alias),
                Some(s) if matches!(self.symbol(s).kind, Kind::Type | Kind::TypeParam) => {
                    let info = self.seen_info(t, s);
                    match *self.ty(info) {
                        Type::Bounds(_, hi) => self.holder(hi) == Holder::None,
                        Type::Lambda { .. } => false,
                        _ => self.is_generic(info),
                    }
                }
                _ => self.widen_once(t).is_some_and(|w| self.is_generic(w)),
            },
            _ => self.widen_once(t).is_some_and(|w| self.is_generic(w)),
        }
    }

    /// The alias, class or opaque type by which the class of the prefix of abstract type reference
    /// `t` overrides it (dotty's `dealias` of a member found through the prefix).
    pub fn overriding_member(&mut self, t: TypeId) -> Option<TypeId> {
        let prefix = match *self.ty(t) {
            Type::Sym(p, _) => p?,
            Type::TypeRef(p, _) => p,
            _ => return None,
        };
        let s = self.referenced(t)?;
        self.overriding_definition(prefix, s)
    }

    /// The body of match type case `case`, under its captures' lambda if any.
    fn case_body(&self, case: TypeId) -> Option<TypeId> {
        let case = self.lambda(case).map_or(case, |l| l.result);
        match *self.ty(case) {
            Type::MatchCase(_, body) => Some(body),
            _ => None,
        }
    }

    /// Whether `tycon` is an abstract type or type parameter, not a class or alias.
    fn is_abstract(&mut self, tycon: TypeId) -> bool {
        let Some(s) = self.referenced(tycon) else { return false };
        let info = self.info(s);
        let info = self.lambda_bounds(info);
        matches!(self.symbol(s).kind, Kind::Type | Kind::TypeParam) && self.bounds(info).is_some()
    }

    /// The kind of array that can hold every value of type `t`, of a match type that does not reduce
    /// those of its bound.
    fn holder(&mut self, t: TypeId) -> Holder {
        match *self.ty(t) {
            Type::Annotated(u, _)
            | Type::Flexible(u)
            | Type::Refined(u, _, _)
            | Type::Rec(_, u)
            | Type::Alias(u)
            | Type::Bounds(_, u) => self.holder(u),
            Type::Applied(c, list) => {
                let args = self.types_of(list).to_vec();
                let alias = self.expand(c, &args);
                if alias.is_none()
                    && let Some(member) = self.overriding_member(c)
                {
                    let applied = self.intern_type(Type::Applied(member, list));
                    let reduced = self.dealias_step(applied);
                    return self.holder(reduced);
                }
                let expanded =
                    alias.or_else(|| self.expand_opaque(c, &args)).or_else(|| self.expand_upper(c, &args));
                match expanded {
                    Some(u) => self.holder(u),
                    None => self.holder(c),
                }
            }
            Type::And(a, b) => match (self.holder(a), self.holder(b)) {
                (x, y) if x == y => x,
                (Holder::None, y) => y,
                (x, _) => x,
            },
            Type::Or(a, b, _) => match (self.holder(a), self.holder(b)) {
                (x, y) if x == y => x,
                _ => Holder::None,
            },
            Type::Sym(..) | Type::TypeRef(..) => {
                if let Some(c) = self.class_name(t) {
                    return match self.special_class(&c) {
                        _ if UNBOUNDED.contains(&c.as_str()) => Holder::None,
                        _ if self.scala2_erasure() && !self.holds_references(t, &c) => Holder::None,
                        Some(p) if p.is_primitive() => Holder::Prim(p),
                        _ => Holder::Object,
                    };
                }
                if let Some(alias) = self.overriding_member(t) {
                    return self.holder(alias);
                }
                let Some(s) = self.referenced(t) else { return Holder::None };
                let info = self.seen_info(t, s);
                if self.lambda(info).is_some() { Holder::None } else { self.holder(info) }
            }
            Type::Match { bound, .. } => {
                let upper = self.try_normalize(t).unwrap_or(bound);
                self.holder(upper)
            }
            _ => self.widen_once(t).map_or(Holder::None, |w| self.holder(w)),
        }
    }

    /// Whether class reference `t` of full name `name` derives from `Object` or is `Null` or
    /// `Nothing`.
    fn holds_references(&mut self, t: TypeId, name: &str) -> bool {
        let object = self.defn().object;
        let derives = self.class_symbol(t).is_some_and(|c| self.derives_from(c, object));
        derives || name == "scala.Null" || name == "scala.Nothing"
    }

    /// The info of type `s` that reference `t` names: an opaque type's alias or a type member's
    /// bounds seen from the prefix of `t`, or given by a refinement of the prefix's type (dotty's
    /// `translucentSuperType`).
    fn seen_info(&mut self, t: TypeId, s: SymbolId) -> TypeId {
        if self.opaque_alias(s).is_some()
            && let Some(alias) = self.seen_opaque_rhs(t)
        {
            return alias;
        }
        let prefix = match *self.ty(t) {
            Type::Sym(Some(p), _) | Type::TypeRef(p, _) => p,
            _ => return self.info(s),
        };
        if self.symbol(s).kind == Kind::Type {
            return self.member_info(prefix, s);
        }
        match self.wildcard_param_upper(prefix, s) {
            Some(hi) => self.intern_type(Type::Bounds(crate::NOTHING, hi)),
            None => self.info(s),
        }
    }
}
