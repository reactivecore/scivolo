// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! dotty's `checkOverride` for each member of a class and each base member it overrides.

use super::super::{Refusal, Typer};
use super::override_kinds::{
    is_final_for_override, kind_refusal, marking_error, report_final_override, report_override_error,
};
use super::result_conformance::result_conforms;
use super::{OverrideChecks, UNCHECKED_OVERRIDE, overridable};
use names::{name_kinds, nme};
use syntax::ast::flags as f;
use tasty::tags::{EXTENSION, FINAL, INLINE};
use tasty::{Kind, SymbolId};

impl OverrideChecks {
    /// Why a member of `own`, the class's declarations, may not override a member of a base
    /// class, if one may not: as a non-inline member overriding an inline method, a member of
    /// another `@targetName` or kind or with other empty parameter lists, or an abstract member
    /// overriding a concrete one; reports a member without `override` (dotty's `overrideError`,
    /// E164), refused under `-source 3.0-migration` for a Java interface's default method.
    pub fn member_refusal(&self, t: &mut Typer<'_>, own: Vec<SymbolId>) -> Option<Refusal> {
        let site = self.site;
        for d in own {
            let (name, kind) = (t.u.symbol(d).name.clone(), t.u.symbol(d).kind);
            let exempt = f::PRIVATE.or(f::SYNTHETIC);
            let getter = name.contains(name_kinds::DEFAULT_GETTER);
            let flags = t.syms.flags.get(&d).copied();
            if !kind.is_term()
                || kind == Kind::Param
                || name == nme::CONSTRUCTOR
                || getter
                || name.starts_with(nme::LOCAL_DUMMY_PREFIX)
                || flags.is_none_or(|fl| fl.is_one_of(exempt))
            {
                continue;
            }
            let flags = flags.unwrap_or_default();
            for &b in &self.bases {
                for m in overridable(t.u, b, &name) {
                    t.complete(m);
                    if !t.matches_loosely(site, d, m) {
                        continue;
                    }
                    if t.u.symbol(d).run_name() != t.u.symbol(m).run_name() {
                        if !t.u.info_matches(site, d, m) {
                            continue;
                        }
                        return Some("override with another @targetName".into());
                    }
                    if is_final_for_override(t, m) {
                        report_final_override(t, site, (d, m), self.span);
                        continue;
                    }
                    if let Some(reason) = marking_error(t, d, m) {
                        report_override_error(t, site, (d, m), self.span, reason);
                        continue;
                    }
                    let inline = |t: &Typer<'_>, s: SymbolId| t.u.symbol(s).flags.has(INLINE);
                    let inline_value = inline(t, d) && kind != Kind::Def && inline(t, m);
                    let changed = inline(t, d) && t.inline_params(d) != t.inline_params(m);
                    if inline(t, m) && !inline(t, d) || inline_value || changed {
                        return Some(
                            "override of an inline method by an inline value or a non-inline member, \
                             or changing inline parameters"
                                .into(),
                        );
                    }
                    if let Some(what) = kind_refusal(t, d, m) {
                        return Some(what);
                    }
                    if t.overrides_other_nullary(self.cls, d, m) {
                        return Some("override changing empty parameter lists".into());
                    }
                    if !t.is_concrete(m) {
                        continue;
                    }
                    if flags.is(f::DEFERRED) {
                        if self.overrides_only_concretely(t, d, m) {
                            return Some("abstract member overriding a concrete one".into());
                        }
                        continue;
                    }
                    if !flags.is(f::OVERRIDE)
                        && !flags.is(f::ABS_OVERRIDE)
                        && !t.u.is_annotated(d, UNCHECKED_OVERRIDE)
                    {
                        let java_default =
                            t.u.symbol(m).owner.is_some_and(|o| t.u.is_java_defined(o) && t.u.is_trait(o));
                        if java_default && t.source_version.migrate_to_3() {
                            return Some("override without override modifier".into());
                        }
                        let reason = match flags.is(f::EXPORTED) {
                            true => "cannot override since it comes from an export",
                            false => "needs `override` modifier",
                        };
                        report_override_error(t, site, (d, m), self.span, reason);
                    }
                }
            }
        }
        None
    }

    /// Whether abstract member `d` may not override concrete member `m` (dotty's `checkOverride`
    /// for a deferred member): `m` is final, of a final class or a value, one of them is an
    /// extension method, or `d`'s result type does not conform to `m`'s.
    fn overrides_only_concretely(&self, t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> bool {
        let (sd, sm) = (t.u.symbol(d), t.u.symbol(m));
        let final_owner = sm.owner.is_some_and(|o| t.u.symbol(o).flags.has(FINAL) || t.u.is_module_class(o));
        let refused = sm.flags.has(FINAL)
            || final_owner
            || sm.kind != Kind::Def
            || sd.flags.has(EXTENSION) != sm.flags.has(EXTENSION);
        refused || !result_conforms(t, self.site, d, m)
    }
}
