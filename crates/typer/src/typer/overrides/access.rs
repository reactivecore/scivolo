// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! dotty's "has weaker access privileges" check of `checkOverride`.

use super::super::Typer;
use super::override_kinds::report_override_error;
use super::result_types::is_checked_term;
use super::{OverrideChecks, overridable};
use crate::sealed::is_contained_in;
use tasty::SymbolId;
use tasty::tags::{PRIVATE, PROTECTED, PROTECTEDqualified, TRAIT};

impl OverrideChecks {
    /// Reports the members that override another with weaker access, as protected `f` of
    /// `class P { protected def f = 1 }` over `f` of `trait A { def f: Int }` in
    /// `class B extends P with A`: a member of `own`, the class's declarations, an inherited
    /// member, or a concrete member of a base class over an abstract one of `own`; returns whether
    /// it reported one.
    pub fn weaker_access(&self, t: &mut Typer<'_>, own: &[SymbolId]) -> bool {
        let mut pairs = Vec::new();
        for &d in own {
            if t.u.symbol(d).is_private() || !is_checked_term(t, d) {
                continue;
            }
            let name = t.u.symbol(d).name.clone();
            for &b in &self.bases {
                for m in overridable(t.u, b, &name) {
                    t.complete(m);
                    if !t.same_member(self.site, d, m) {
                        continue;
                    }
                    pairs.push((d, m));
                    if !t.is_concrete(d) && t.is_concrete(m) {
                        pairs.push((m, d));
                    }
                }
            }
        }
        let inherited = self.inherited_pairs(t);
        pairs.extend(inherited.into_iter().filter(|&(d, m)| !both_java_classes(t, d, m)));

        let mut reported = false;
        for (d, m) in pairs {
            if !access_ok(t, d, m) {
                let reason = weaker_access_reason(t, m);
                report_override_error(t, self.site, (d, m), self.span, &reason);
                reported = true;
            }
        }
        reported
    }
}

/// The rule `member` breaks overriding `other` with weaker access (dotty's `overrideAccessError`).
fn weaker_access_reason(t: &Typer<'_>, other: SymbolId) -> String {
    let flags = t.u.symbol(other).flags;
    let access = match flags.has(PROTECTED) || flags.has(PROTECTEDqualified) {
        true => "at least protected",
        false => "public",
    };
    format!("has weaker access privileges; it should be {access}")
}

/// Whether `member` may override `other` as far as access goes: it is public, or protected if
/// `other` is, with an access boundary containing `other`'s or being the companion object of a
/// class `other`'s boundary is outside blocks, or `other` is a protected Java member (dotty's
/// `isOverrideAccessOK`).
fn access_ok(t: &mut Typer<'_>, member: SymbolId, other: SymbolId) -> bool {
    let Some(base) = t.u.symbol(member).owner else { return true };
    let Some(mb) = boundary(t, member, base) else { return true };
    let protected = |t: &Typer<'_>, s: SymbolId| {
        let flags = t.u.symbol(s).flags;
        flags.has(PROTECTED) || flags.has(PROTECTEDqualified)
    };
    if protected(t, other) && !protected(t, member) {
        return false;
    }
    let java_protected = t.u.symbol(other).flags.has(PROTECTED) && t.is_java_member(other);
    let Some(ob) = boundary(t, other, base) else { return java_protected };
    let companion = t.u.is_class(ob)
        && !t.u.is_local(ob)
        && t.u.is_module_class(mb)
        && t.u.companion_class(mb) == Some(ob);
    is_contained_in(t.u, ob, mb) || companion || java_protected
}

/// The access boundary of `s` seen from class `base`, `None` if public: `base` for a protected
/// member without qualifier (dotty's `accessBoundary(base)`).
fn boundary(t: &mut Typer<'_>, s: SymbolId, base: SymbolId) -> Option<SymbolId> {
    let found = t.access_boundary(s)?;
    let flags = t.u.symbol(s).flags;
    let qualified = t.syms.private_within.contains_key(&s) || t.u.access_qualifier(s).is_some();
    let plain_protected = flags.has(PROTECTED) && !flags.has(PRIVATE) && !qualified;
    Some(if plain_protected { base } else { found })
}

/// Whether `d` and `m` are both members of Java classes, which javac checks.
fn both_java_classes(t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> bool {
    [d, m].into_iter().all(|s| {
        let class = t.u.symbol(s).owner.is_some_and(|o| !t.u.symbol(o).flags.has(TRAIT));
        class && t.is_java_member(s)
    })
}
