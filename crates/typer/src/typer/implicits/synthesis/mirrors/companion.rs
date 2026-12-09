// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/SyntheticMembers.scala
//! The mirror method a companion object defined in source gets after the typer (dotty's
//! `SyntheticMembers.addMirrorSupport`): `fromProduct` of a product mirror, `ordinal` of a sum
//! mirror.

use super::product::product_companion;
use super::sum::sum_companion;
use super::why_not::{MirrorSite, Why, why_not_product, why_not_sum};
use crate::defn::{INT, MIRROR_PRODUCT, MIRROR_SUM, PRODUCT};
use crate::typer::Typer;
use names::nme;
use tasty::tags::{CASE, ENUM, SEALED, SYNTHETIC};
use tasty::{Kind, SymbolId, Type, TypeId};

/// The mirror method of a companion object: its name, the class declaring it, the one parameter
/// type a matching method takes and the type its result conforms to.
pub struct CompanionMirror {
    /// The class the object is the companion of.
    pub linked: SymbolId,
    pub name: &'static str,
    /// `Mirror.Product` or `Mirror.Sum`.
    pub mirror: SymbolId,
    pub param: SymbolId,
    pub result: TypeId,
}

impl Typer<'_> {
    /// Determines the mirror method companion object class `module_class` gets: `fromProduct`
    /// for the companion of a generic product case class, `ordinal` for that of a sealed class
    /// other than an enum that is a generic sum seen from the object; none for a case object or
    /// another object.
    pub fn companion_mirror(&mut self, module_class: SymbolId) -> Option<CompanionMirror> {
        let linked = self.u.companion_class(module_class)?;
        if self.u.symbol(module_class).flags.has(CASE) {
            return None;
        }
        let served =
            |t: &mut Self, m: Option<SymbolId>| m.and_then(|m| t.u.module_class(m)) == Some(module_class);
        let flags = self.u.symbol(linked).flags;
        let companion = product_companion(self.u, linked);
        if served(self, companion) && why_not_product(self, linked, module_class).is_generic() {
            let (mirror, param) =
                (self.resolve_full_name(MIRROR_PRODUCT, true)?, self.resolve_full_name(PRODUCT, true)?);
            let result = crate::defn::type_ref(self.u, linked);
            return Some(CompanionMirror { linked, name: nme::FROM_PRODUCT, mirror, param, result });
        }
        let companion = sum_companion(self, linked);
        if !flags.has(SEALED) || flags.has(ENUM) || !served(self, companion) {
            return None;
        }
        let site = MirrorSite { owner: module_class, pre: None, companion: true };
        let Ok(Why::Generic) = why_not_sum(self, linked, site) else { return None };
        let mirror = self.resolve_full_name(MIRROR_SUM, true)?;
        let result = self.u.class_ref(INT);
        Some(CompanionMirror { linked, name: nme::ORDINAL, mirror, param: linked, result })
    }

    /// Finds the method of object class `module_class` that keeps `mirror`'s method from being
    /// synthesized (dotty's `existingDef`): its own or the first concrete inherited one of that
    /// name, written in source or the library, taking one value of the method's parameter class,
    /// seen from the object.
    pub fn existing_mirror_method(
        &mut self,
        module_class: SymbolId,
        mirror: &CompanionMirror,
    ) -> Option<SymbolId> {
        let bases = self.u.linearization(module_class);
        let methods: Vec<SymbolId> =
            bases.into_iter().flat_map(|b| self.u.decls_named(b, mirror.name)).collect();
        methods.into_iter().find(|&m| {
            let s = self.u.symbol(m);
            let own = s.owner == Some(module_class);
            let candidate = s.kind == Kind::Def && !s.flags.has(SYNTHETIC);
            let concrete = match s.tree.is_some() {
                true => self.u.body(m).is_some(),
                false => !self.u.is_deferred(m),
            };
            candidate && (own || concrete) && self.matches_mirror_method(module_class, mirror, m)
        })
    }

    /// Determines whether method `m` of object class `module_class` matches `mirror`'s method as
    /// seen from the object: it has its name, no type parameters and one parameter clause taking
    /// one value of the method's parameter class, as `ordinal(x: K)` or, in `object K extends B[K]`,
    /// `ordinal(x: T)` of `trait B[T]`.
    pub fn matches_mirror_method(
        &mut self,
        module_class: SymbolId,
        mirror: &CompanionMirror,
        m: SymbolId,
    ) -> bool {
        let u = &mut *self.u;
        let this = u.this_type(module_class);
        let info = u.member_info(this, m);
        if matches!(*u.ty(info), Type::Poly { .. }) || u.symbol(m).name != mirror.name {
            return false;
        }
        let params = u.param_clauses(info);
        let [(_, ps)] = params.as_slice() else { return false };
        ps.len() == 1 && u.class_symbol(ps[0]) == Some(mirror.param)
    }
}
