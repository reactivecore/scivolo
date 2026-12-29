// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//! The erasure of references to symbols.

use super::{Erased, object};
use crate::tags::OBJECT as MODULE;
use crate::types::{Type, TypeId};
use crate::{Kind, SymbolId, Universe};

impl Universe {
    /// The erasure of member `s` of `prefix`: of alias or opaque type `s` seen from the prefix, as
    /// `String` for `N.T` with `trait S[A] { opaque type T = A }` and `object N extends S[String]`
    /// (dotty erases after `ElimOpaque` made `T` an alias), of the info a
    /// refinement of the prefix's type gives abstract type `s`, of the alias or opaque type by which
    /// the prefix's class overrides it, of abstract type `s`'s bounds seen from the prefix and met with those
    /// of the members of the prefix's type it meets (`overriding_bounds`), of the argument the
    /// prefix's type gives class type parameter `s`, for a wildcard met with the bounds of `s`
    /// (`x.T` of `x: EventListenerProxy[?]` is an `EventListener`), of value `s`'s type seen from
    /// the prefix, else of `s`.
    pub fn erase_member(&mut self, prefix: TypeId, s: SymbolId) -> Erased {
        if let Some(arg) = self.arg_for_param(prefix, s) {
            let seen = self.wildcard_param_alias(prefix, s).or_else(|| self.wildcard_param_upper(prefix, s));
            return self.erase(seen.unwrap_or(arg));
        }
        let (kind, flags) = (self.symbol(s).kind, self.symbol(s).flags);
        if matches!(kind, Kind::Val | Kind::Def) && !flags.has(MODULE) {
            let info = self.member_info(prefix, s);
            return match kind {
                Kind::Def => self.erase_widened(info),
                _ => self.erase(info),
            };
        }
        if let Some(alias) = self.opaque_alias(s).or_else(|| self.alias_of(s))
            && let Some(owner) = self.symbol(s).owner.filter(|&o| self.symbol(o).kind == Kind::Class)
        {
            let seen = self.as_seen_from(alias, prefix, owner);
            return self.erase(seen);
        }
        if self.symbol(s).kind == Kind::Type {
            if self.refinement_info(prefix, s).is_some() {
                let info = self.member_info(prefix, s);
                return self.erase(info);
            }
            if let Some(a) = self.overriding_alias(prefix, s).or_else(|| self.overriding_opaque(prefix, s)) {
                return self.erase(a);
            }
            let met = self.overriding_bounds(prefix, s);
            let info = met.unwrap_or_else(|| self.member_info(prefix, s));
            return self.erase(info);
        }
        self.erase_symbol(s)
    }

    /// The erasure of a reference to `s`: a class, an abstract type's bound, an alias, an
    /// object's class, a value's type.
    pub fn erase_symbol(&mut self, s: SymbolId) -> Erased {
        match self.symbol(s).kind {
            Kind::Class => {
                if let Some(e) = self.erased_class_memo(s) {
                    debug_assert_eq!(e, self.erase_class(s).0, "remembered erasure of {}", self.full_name(s));
                    return e;
                }
                let generation = self.generation();
                let (e, value_class) = self.erase_class(s);
                if !value_class {
                    self.remember_erased_class(s, generation, &e);
                }
                e
            }
            Kind::Val if self.symbol(s).flags.has(MODULE) => match self.module_class(s) {
                Some(c) => Erased::Class(self.erased_class_name(c)),
                None => object(),
            },
            Kind::Type | Kind::TypeParam | Kind::Val | Kind::Param => {
                let info = self.opaque_alias(s).unwrap_or_else(|| self.info(s));
                self.erase(info)
            }
            Kind::Def => {
                let info = self.info(s);
                self.erase_widened(info)
            }
            Kind::Package => Erased::Class(self.full_name(s)),
        }
    }

    /// The erasure of a singleton type of a term of type `info`: of its result for a
    /// parameterless method.
    fn erase_widened(&mut self, info: TypeId) -> Erased {
        match *self.ty(info) {
            Type::ByName(result) => self.erase(result),
            Type::Method { .. } | Type::Poly { .. } => object(),
            _ => self.erase(info),
        }
    }

    /// The erasure of a reference to class `s`, and whether it is a value class.
    fn erase_class(&mut self, s: SymbolId) -> (Erased, bool) {
        let named = self.full_name_starts_with(s, "scala.") || self.has_full_name(s, crate::defn::OBJECT);
        if named && let Some(e) = self.special_class(&self.full_name(s)) {
            return (e, false);
        }
        match self.underlying(s) {
            Some(value) => {
                let info = self.info(value);
                (self.erase(info), true)
            }
            None => (Erased::Class(self.erased_class_name(s)), false),
        }
    }
}
