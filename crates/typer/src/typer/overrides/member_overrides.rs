// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! dotty's `checkOverride` for each member of a class and each base member it overrides.

use super::super::experimental::deprecation::{deprecated_overriding, skip, warn};
use super::super::{Refusal, Typer};
use super::override_kinds::{
    INCOMPATIBLE, definition_span, final_error, is_final_for_override, is_marked_override, kind_error,
    located, marking_error, of_type, report_override_error, target_name_error,
};
use super::{OverrideChecks, overridable};
use names::{name_kinds, nme};
use syntax::ast::flags as f;
use tasty::tags::{EXTENSION, INLINE};
use tasty::{Kind, SymbolId};

impl OverrideChecks {
    /// Reports each member of `own`, the class's declarations, that may not override a member of a
    /// base class (dotty's `overrideError`, E164): one of another `@targetName`, without
    /// `override`, of another kind, as a `def` overriding a `val`, or with other empty parameter
    /// lists. Returns why the class is refused if one overrides another in a way not supported, as
    /// an abstract value a concrete one, or without `override` a Java interface's default method
    /// under `-source 3.0-migration`.
    pub fn member_refusal(&self, t: &mut Typer<'_>, own: Vec<SymbolId>) -> Option<Refusal> {
        let mut implemented = Vec::new();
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
            for &b in &self.bases {
                for m in overridable(t.u, b, &name) {
                    t.complete(m);
                    if !t.matches_loosely(self.site, d, m) || !self.matches_after_elim_repeated(t, d, m) {
                        continue;
                    }
                    match self.override_error(t, d, m) {
                        Err(what) => return Some(what),
                        Ok(Some(reason)) => report_override_error(t, self.site, (d, m), self.span, &reason),
                        Ok(None) => {
                            self.check_deprecated_overriding(t, d, m);
                            if t.is_concrete(m) && !t.is_concrete(d) {
                                implemented.push((m, d));
                            }
                        }
                    }
                }
            }
        }
        implemented.into_iter().find_map(|(m, d)| self.implementation_refusal(t, m, d))
    }

    /// Determines the first rule of dotty's `checkOverride` that member `d` breaks overriding `m`;
    /// the refusal if the pair is not supported. Reports changed inline parameters itself.
    fn override_error(&self, t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> Result<Option<String>, Refusal> {
        if t.u.symbol(d).run_name() != t.u.symbol(m).run_name() {
            return Ok(Some(target_name_error(t, d, m)));
        }
        if is_final_for_override(t, m) {
            return Ok(Some(final_error(t, m)));
        }
        if let Some(reason) = marking_error(t, d, m) {
            return Ok(Some(reason.into()));
        }
        if let Some(reason) = missing_override(t, d, m)? {
            return Ok(Some(reason.into()));
        }
        if let Some(reason) = kind_error(t, d, m) {
            return Ok(Some(reason.into()));
        }
        let inline = |s: SymbolId| t.u.symbol(s).flags.has(INLINE);
        if inline(d) && inline(m) && t.u.symbol(d).kind != Kind::Def {
            return Err("inline value overriding an inline member".into());
        }
        if inline(d) && check_inline_params(t, d, m) {
            return Ok(None);
        }
        Ok(t.overrides_other_nullary(self.cls, d, m).then(|| INCOMPATIBLE.into()))
    }

    /// Warns that member `d` overrides `m`, which has `@deprecatedOverriding`, unless the class or
    /// an owner is deprecated: at `d` if the class declares it, else at the class's name with `d`'s
    /// owner shown, as `object E extends B, D` where `D.f` overrides `B.f` (dotty's
    /// `overrideDeprecation`). Returns whether it warned.
    pub fn check_deprecated_overriding(&self, t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> bool {
        let Some((message, since)) = deprecated_overriding(t.u, m) else { return false };
        if skip(t.u, d, self.cls) {
            return false;
        }
        let own = t.u.symbol(d).owner == Some(self.cls);
        let message = match message.is_empty() {
            true => {
                let shown = if own { t.syms.described(t.u, d) } else { located(t, d) };
                format!("{shown}{} should be removed or renamed.", of_type(t, self.site, d))
            }
            false => message,
        };
        let since = if since.is_empty() { since } else { format!(" since {since}") };
        let other = format!("{}{}", located(t, m), of_type(t, self.site, m));
        let text = format!("overriding {other} is deprecated{since};\n  {message}");
        let span = if own { definition_span(t, d).unwrap_or(self.span) } else { self.span.focus() };
        warn(t, span, text, t.u.full_name(m));
        true
    }

    /// Reports at the class that inherited concrete member `m` may not implement `d`, the abstract
    /// member of the class that overrides it; the refusal if the pair is not supported.
    fn implementation_refusal(&self, t: &mut Typer<'_>, m: SymbolId, d: SymbolId) -> Option<Refusal> {
        if let Some(reason) = kind_error(t, m, d) {
            report_override_error(t, self.site, (m, d), self.span, reason);
            return None;
        }
        overrides_only_concretely(t, d, m).then(|| "abstract member overriding a concrete one".into())
    }
}

/// Determines what dotty reports if concrete member `d` overrides concrete member or deferred
/// given `m` without `override`; the refusal of one that overrides a Java interface's default
/// method under `-source 3.0-migration`, which dotty marks.
fn missing_override(t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> Result<Option<&'static str>, Refusal> {
    let needed = t.is_concrete(m) || t.is_deferred_given(m);
    if !needed || !t.is_concrete(d) || is_marked_override(t, d) {
        return Ok(None);
    }
    let java_default = t.u.symbol(m).owner.is_some_and(|o| t.u.is_java_defined(o) && t.u.is_trait(o));
    if java_default && t.source_version.migrate_to_3() {
        return Err("override without override modifier".into());
    }
    let exported = t.syms.flags.get(&d).is_some_and(|fl| fl.is(f::EXPORTED));
    Ok(Some(match exported {
        true => "cannot override since it comes from an export",
        false => "needs `override` modifier",
    }))
}

/// Reports at its name the first parameter of concrete inline method `d` that is inline where that
/// of `m`, which `d` overrides, is not, or the other way round (dotty's
/// `checkInlineOverrideParameters`); returns whether there is one.
fn check_inline_params(t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> bool {
    if !t.is_concrete(d) {
        return false;
    }
    let (own, other) = (t.inline_params(d), t.inline_params(m));
    let Some(i) = own.iter().zip(&other).position(|(a, b)| a != b) else { return false };
    let text = match other[i] {
        true => "Cannot override inline parameter with a non-inline parameter",
        false => "Cannot override non-inline parameter with an inline parameter",
    };
    let param = t.syms.param_clauses.get(&d).and_then(|clauses| clauses.iter().flatten().nth(i));
    let tree = param.and_then(|p| t.syms.param_trees.get(p)).or_else(|| t.syms.def_trees.get(&d));
    if let Some(&tree) = tree {
        t.error_at(t.ast.span(tree).focus(), text);
    }
    true
}

/// Whether abstract member `d` overrides concrete member `m` in a way the subset leaves out: `m` is
/// of a final class or a value, or one of them is an extension method.
fn overrides_only_concretely(t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> bool {
    let owner = t.u.symbol(m).owner;
    let final_owner = owner.is_some_and(|o| t.u.is_class_final_as_in_jdk(o) || t.u.is_module_class(o));
    let (sd, sm) = (t.u.symbol(d), t.u.symbol(m));
    final_owner || sm.kind != Kind::Def || sd.flags.has(EXTENSION) != sm.flags.has(EXTENSION)
}
