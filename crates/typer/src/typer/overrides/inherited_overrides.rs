// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! dotty's `checkOverride` for the overriding pairs of two inherited members.

use super::super::Typer;
use super::override_kinds::{
    INCOMPATIBLE, final_error, is_final_for_override, is_marked_override, kind_error, located,
    report_override_error,
};
use super::{OverrideChecks, overridable};
use names::name_kinds;
use syntax::ast::flags as f;
use tasty::tags::SYNTHETIC;
use tasty::{SymbolId, Type};

impl OverrideChecks {
    /// Notes an error (E164) for each pair of inherited members the class's parents do not check
    /// whose overriding member overrides a final member, inherits in conflict, overrides by
    /// accident, is of another kind, as a `def` implementing a `val`, or has an incompatible type,
    /// as `foo` of `trait B[X] extends A[X]` over `foo` of `A` in `object C extends B[Int]`; whether
    /// it noted one. Else warns at the class of the first other pair, by the overriding member's
    /// owner in the linearization and its place among the owner's declarations, whose overridden
    /// member has `@deprecatedOverriding`; later ones at the same place are hidden, as by dotty's
    /// reporter.
    pub fn inherited_overrides(&self, t: &mut Typer<'_>) -> bool {
        let (mut reported, mut matching) = (false, Vec::new());
        for (d, m) in self.inherited_pairs(t) {
            if let Some(reason) = self.inherited_error(t, d, m) {
                report_override_error(t, self.site, (d, m), self.span, &reason);
                reported = true;
            } else if t.u.info_matches(self.site, d, m) && t.u.parameters_agree(self.site, d, m) {
                matching.push((d, m));
            }
        }
        if !reported {
            let lin = t.u.linearization(self.cls);
            let place = |t: &Typer<'_>, d: SymbolId| {
                let owner = t.u.symbol(d).owner;
                let base = lin.iter().position(|&b| Some(b) == owner);
                let decl = owner.and_then(|o| t.u.symbol(o).decls.iter().position(|&s| s == d));
                (base, decl)
            };
            matching.sort_by_key(|&(d, _)| place(t, d));
            for (d, m) in matching {
                if self.check_deprecated_overriding(t, d, m) {
                    break;
                }
            }
        }
        reported
    }

    /// The rule inherited member `d` breaks overriding inherited member `m`, if it breaks one.
    fn inherited_error(&self, t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> Option<String> {
        if !t.u.info_matches(self.site, d, m) || !t.u.parameters_agree(self.site, d, m) {
            return None;
        }
        if is_final_for_override(t, m) {
            return Some(final_error(t, m));
        }
        let (Some(od), Some(om)) = (t.u.symbol(d).owner, t.u.symbol(m).owner) else { return None };
        if both_concrete_scala(t, d, m) {
            let marked = is_marked_override(t, d);
            if !marked && !t.u.derives_from(om, od) {
                let class = t.syms.described(t.u, self.cls);
                let (other, member) = (located(t, m), located(t, d));
                return Some(format!(
                    "{class} inherits conflicting members:\n  {other}  and\n  {member}\n(Note: this can be resolved by declaring an override in {class}.)"
                ));
            }
            let through_self = t.u.self_type_bases(od).into_iter().any(|b| t.u.derives_from(b, om));
            if marked && !t.u.derives_from(od, om) && !through_self && !overrides_in_common(t, d, m) {
                return Some(
                    "cannot override a concrete member without a third member that's overridden by both \
                     (this rule is designed to prevent ``accidental overrides'')"
                        .to_string(),
                );
            }
        }
        if let Some(reason) = kind_error(t, d, m) {
            return Some(reason.to_string());
        }
        let incompatible = t.overrides_other_nullary(self.cls, d, m) || self.incompatible_pair(t, d, m);
        incompatible.then(|| INCOMPATIBLE.to_string())
    }
}

/// Whether members `d` and `m` override a member in common in their owners, those of their
/// owners' self types too (dotty's `extendedOverriddenSymbols` intersected).
fn overrides_in_common(t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> bool {
    let of_m = overridden_in_owner(t, m);
    overridden_in_owner(t, d).iter().any(|s| of_m.contains(s))
}

/// The members that member `s` overrides in its owner: those of the owner's base classes and
/// self type it matches seen from the owner's `this`.
fn overridden_in_owner(t: &mut Typer<'_>, s: SymbolId) -> Vec<SymbolId> {
    let Some(owner) = t.u.symbol(s).owner else { return Vec::new() };
    let name = t.u.symbol(s).name.clone();
    let this = crate::defn::type_ref(t.u, owner);
    let this = t.u.intern_type(Type::This(this));
    let mut bases: Vec<SymbolId> = t.u.linearization(owner).into_iter().skip(1).collect();
    bases.extend(t.u.self_type_bases(owner));
    let mut found = Vec::new();
    for b in bases {
        for o in overridable(t.u, b, &name) {
            t.complete(o);
            if t.matches_loosely(this, s, o) {
                found.push(o);
            }
        }
    }
    found
}

/// Whether `d` and `m` are concrete members of Scala classes, neither synthetic nor a default
/// getter.
fn both_concrete_scala(t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> bool {
    [d, m].into_iter().all(|s| {
        let sym = t.u.symbol(s);
        let synthetic =
            sym.flags.has(SYNTHETIC) || t.syms.flags.get(&s).is_some_and(|fl| fl.is(f::SYNTHETIC));
        let plain = !synthetic && !sym.name.contains(name_kinds::DEFAULT_GETTER);
        plain && t.is_concrete(s) && !t.is_java_member(s)
    })
}
