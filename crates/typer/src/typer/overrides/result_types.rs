// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//   compiler/src/dotty/tools/dotc/transform/OverridingPairs.scala
//! dotty's "has incompatible type" check of `checkOverride`: an overriding member's type must
//! conform to the overridden one's (`isOverridingPair`).

use super::super::Typer;
use super::clauses::split_bounds;
use super::override_kinds::report_override_error;
use super::overriding_aliases::conforms_overridden;
use super::result_conformance::result_conforms;
use super::{OverrideChecks, overridable};
use names::{name_kinds, nme};
use syntax::ast::flags as f;
use tasty::tags::{ABSTRACT, TRAIT};
use tasty::{Kind, SymbolId, Type};

impl OverrideChecks {
    /// Reports the members of `own`, the class's declarations, that override another with an
    /// incompatible type at their names, and the first pair of inherited members that do at the
    /// class (dotty's `overrideError` "has incompatible type", E164); noted for
    /// `report_refchecks_errors`. A concrete class inheriting such a pair is refused instead, as
    /// dotty's `checkRealizableBounds` rejects it first. Returns whether it reported or refused.
    pub fn report_incompatible_types(&self, t: &mut Typer<'_>, own: &[SymbolId]) -> bool {
        let mut pairs = self.incompatible_term_members(t, own);
        pairs.extend(self.incompatible_type_members(t, own));
        if let Some(pair) = self.incompatible_inherited_types(t) {
            let class = t.u.symbol(self.cls);
            if !class.flags.has(ABSTRACT) && !class.flags.has(TRAIT) {
                t.unsupported_at(
                    self.span,
                    "concrete class with conflicting bounds of an inherited type member",
                );
                return true;
            }
            pairs.push(pair);
        }
        for &pair in &pairs {
            report_override_error(t, self.site, pair, self.span, "has incompatible type");
        }
        !pairs.is_empty()
    }

    /// The type members of `own`, the class's declarations, with a type member of a base class
    /// each overrides with bounds that do not lie within the overridden bounds, as
    /// `type T = String` overriding `type T <: Int`.
    fn incompatible_type_members(&self, t: &mut Typer<'_>, own: &[SymbolId]) -> Vec<(SymbolId, SymbolId)> {
        let mut pairs = Vec::new();
        for &d in own {
            if t.u.symbol(d).kind != Kind::Type || t.u.symbol(d).is_private() {
                continue;
            }
            let name = t.u.symbol(d).name.clone();
            for &b in &self.bases {
                let others = t.u.symbol(b).decls.to_vec();
                for m in others {
                    let sm = t.u.symbol(m);
                    if sm.name != name || sm.kind != Kind::Type || sm.is_private() {
                        continue;
                    }
                    t.complete(m);
                    if !pairs.iter().any(|&(p, _)| p == d) && !self.bounds_within(t, d, m) {
                        pairs.push((d, m));
                    }
                }
            }
        }
        pairs
    }

    /// Whether the bounds of type member `d`, an alias `(a, a)`, lie within those of `m`, both
    /// seen from the class's `this` or else from the class; those of a higher-kinded member as
    /// type lambdas.
    fn bounds_within(&self, t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> bool {
        let this = t.u.intern_type(Type::This(self.site));
        [this, self.site].into_iter().any(|prefix| {
            let bounds = |t: &mut Typer<'_>, s: SymbolId| {
                let info = t.u.own_member_info(prefix, s);
                split_bounds(t, info)
            };
            let (Some((lo1, hi1)), Some((lo2, hi2))) = (bounds(t, d), bounds(t, m)) else { return true };
            conforms_overridden(t, self.site, lo2, lo1) && conforms_overridden(t, self.site, hi1, hi2)
        })
    }

    /// The term members of `own` with a member of a base class each matches and overrides with
    /// a result type that does not conform to the overridden one, as `def y: String` overriding
    /// `def y: Option[Int]`.
    fn incompatible_term_members(&self, t: &mut Typer<'_>, own: &[SymbolId]) -> Vec<(SymbolId, SymbolId)> {
        let own = own.iter().copied().filter(|&d| t.syms.flags.get(&d).is_some_and(|fl| !fl.is(f::PRIVATE)));
        let own: Vec<SymbolId> = own.collect();
        own.into_iter().filter_map(|d| Some((d, self.incompatible_with(t, d)?))).collect()
    }

    /// The first member of a base class that term member `d` overrides with an incompatible
    /// result type.
    fn incompatible_with(&self, t: &mut Typer<'_>, d: SymbolId) -> Option<SymbolId> {
        let name = t.u.symbol(d).name.clone();
        if !is_checked_term(t, d) {
            return None;
        }
        for &b in &self.bases {
            for m in overridable(t.u, b, &name) {
                t.complete(m);
                if self.incompatible_pair(t, d, m) {
                    return Some(m);
                }
            }
        }
        None
    }

    /// Whether member `d` overrides member `m`, which it may match with the same signature, with
    /// an incompatible type; members of two Java classes, not interfaces, are not compared.
    pub fn incompatible_pair(&self, t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> bool {
        let java_class = |t: &mut Typer<'_>, s: SymbolId| {
            let owner = t.u.symbol(s).owner.is_some_and(|o| !t.u.symbol(o).flags.has(TRAIT));
            owner && t.is_java_member(s)
        };
        let java = java_class(t, d) && java_class(t, m);
        !java
            && t.u.symbol(d).run_name() == t.u.symbol(m).run_name()
            && t.u.info_matches(self.site, d, m)
            && t.u.parameters_agree(self.site, d, m)
            && !result_conforms(t, self.site, d, m)
    }
}

/// Whether `d` is a value or method other than a constructor or default getter.
pub fn is_checked_term(t: &Typer<'_>, d: SymbolId) -> bool {
    let (kind, name) = (t.u.symbol(d).kind, &t.u.symbol(d).name);
    let exempt = name == nme::CONSTRUCTOR || name.contains(name_kinds::DEFAULT_GETTER);
    matches!(kind, Kind::Def | Kind::Val) && !exempt
}
