// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! The warnings on unused parameters (dotty's `checkParam`, `checkImplicit`,
//! `usedByDefaultGetter`).

use super::defs::is_anonymous_function;
use super::exempt::{
    DEPRECATED, UNUSED, has_annotation, is_annotation_constructor, is_effectively_override, is_main_method,
    is_marker_trait,
};
use super::report::Warning;
use super::{CheckUnused, Def};
use crate::Typer;
use syntax::ast::flags as f;
use syntax::config::Lint;
use tasty::NameKind;
use tasty::SymbolId;

/// The classes of implicit parameters too common to report: `DummyImplicit`, `<:<`, `=:=`.
const UBIQUITOUS: [&str; 3] = ["scala.DummyImplicit", "scala.<:<", "scala.=:="];

impl CheckUnused {
    /// Warns about unused explicit parameter `d` of a method that is no override, not trivial,
    /// deprecated, `@unused` or synthetic; of a primary constructor if its field is private and
    /// unused, not of a case class (dotty's `checkParam`).
    pub fn check_param(&self, typer: &mut Typer, d: Def, out: &mut Vec<Warning>) {
        let Some(m) = typer.u.symbol(d.sym).owner else { return };
        if self.is_param_exempt(typer, d.sym, m) {
            return;
        }
        if typer.is_primary_constructor(m) {
            let Some(alias) = self.unused_field(typer, d.sym, m, false) else { return };
            match typer.syms.flags_of(alias).is(f::LOCAL) {
                true if typer.lints.has(Lint::UnusedExplicits) => out.push(Warning::at(d.span, EXPLICIT)),
                false if typer.lints.has(Lint::UnusedPrivates) => {
                    out.push(Warning::at(d.span, "unused private member"))
                }
                _ => {}
            }
            return;
        }
        let sym = typer.u.symbol(d.sym);
        let reported = typer.lints.has(Lint::UnusedExplicits)
            && !typer.syms.flags_of(d.sym).is(f::SYNTHETIC)
            && !sym.is_synthetic()
            && sym.name_kind == NameKind::Simple
            && !self.is_extension_receiver(typer, d.sym, m)
            && !is_main_method(typer, m)
            && !self.used_by_default_getter(typer, d.sym, m);
        if reported {
            out.push(Warning { span: d.span, text: param_text(typer, m, EXPLICIT), origin: None });
        }
    }

    /// Warns about unused implicit parameter `d` but of a type too common or without members, as
    /// `checkParam` does (dotty's `checkImplicit`).
    pub fn check_implicit(&self, typer: &mut Typer, d: Def, out: &mut Vec<Warning>) {
        let Some(m) = typer.u.symbol(d.sym).owner else { return };
        if !typer.lints.has(Lint::UnusedImplicits) || self.is_param_exempt(typer, d.sym, m) {
            return;
        }
        if is_anonymous_function(typer, m) || self.is_ubiquitous(typer, d.sym) {
            return;
        }
        if typer.is_primary_constructor(m) {
            if self.unused_field(typer, d.sym, m, true).is_some() {
                out.push(Warning::at(d.span, IMPLICIT));
            }
        } else if !self.used_by_default_getter(typer, d.sym, m) {
            out.push(Warning { span: d.span, text: param_text(typer, m, IMPLICIT), origin: None });
        }
    }

    /// Whether parameter `p` of method `m` is not reported: `m` is trivial, an override,
    /// deprecated, `@unused`, inline, synthetic but no function, an annotation's constructor or a
    /// member of a value class; `p` is of a singleton type.
    fn is_param_exempt(&self, typer: &mut Typer, p: SymbolId, m: SymbolId) -> bool {
        let synthetic = typer.u.symbol(m).is_synthetic() || typer.syms.flags_of(m).is(f::SYNTHETIC);
        let info = typer.u.info(p);
        let owner = typer.u.symbol(m).owner;
        let any_val = typer.u.defn().any_val;
        let in_value_class = owner
            .zip(any_val)
            .is_some_and(|(c, v)| typer.u.is_class(c) && typer.u.linearization(c).contains(&v));
        self.skip.contains(&m)
            || in_value_class
            || is_effectively_override(typer, m)
            || has_annotation(typer, m, DEPRECATED)
            || has_annotation(typer, m, UNUSED)
            || synthetic && !is_anonymous_function(typer, m)
            || typer.u.is_singleton(info)
            || typer.syms.flags_of(m).is(f::INLINE)
            || is_annotation_constructor(typer, m)
    }

    /// Whether implicit parameter `p` is of a type too common to report: `DummyImplicit`, `<:<`,
    /// `=:=`, a class without members, a language feature, a singleton or refinement type.
    fn is_ubiquitous(&self, typer: &mut Typer, p: SymbolId) -> bool {
        let info = typer.u.info(p);
        let tpe = typer.u.dealias(info);
        if typer.u.is_singleton(tpe) || matches!(typer.u.ty(tpe), tasty::Type::Refined(..)) {
            return true;
        }
        let Some(class) = typer.u.class_symbol(tpe) else { return true };
        UBIQUITOUS.iter().any(|&c| typer.u.full_name(class) == c)
            || is_marker_trait(typer, class)
            || typer.u.full_name(class).starts_with("scala.language")
    }

    /// The field of constructor parameter `p` of `ctor` if it is private (or protected in a given
    /// for `implicit`), not a case class's, and unused, as `p` and by default getters.
    fn unused_field(
        &self,
        typer: &mut Typer,
        p: SymbolId,
        ctor: SymbolId,
        implicit: bool,
    ) -> Option<SymbolId> {
        let class = typer.u.symbol(ctor).owner?;
        let name = typer.u.symbol(p).name.clone();
        let mut fields = typer.u.decls_named(class, name.as_str());
        fields.retain(|&a| a != p && typer.u.symbol(a).is_term());
        let [alias] = fields[..] else { return None };
        if !typer.syms.flags_of(alias).is(f::PARAM_ACCESSOR) {
            return None;
        }
        let flags = typer.syms.flags_of(alias);
        let given_class = typer.syms.flags_of(class).is(f::GIVEN);
        let checked = !flags.is(f::CASE_ACCESSOR)
            && (flags.is(f::PRIVATE) || implicit && flags.is(f::PROTECTED) && given_class);
        let used = self.refs.contains(&alias) || self.refs.contains(&p);
        (checked && !used && !self.used_by_default_getter(typer, p, ctor)).then_some(alias)
    }

    /// Whether parameter `p` of method `m` is the receiver of an extension method.
    fn is_extension_receiver(&self, typer: &Typer, p: SymbolId, m: SymbolId) -> bool {
        if !typer.syms.flags_of(m).is(f::EXTENSION_METHOD) {
            return false;
        }
        let clauses = typer.syms.param_clauses.get(&m);
        let first = clauses.and_then(|cs| cs.iter().find(|c| c.iter().any(|&s| typer.u.symbol(s).is_term())));
        first.is_none_or(|c| c.contains(&p))
    }

    /// Whether a default getter of the method of parameter `p`, `m`, uses its own parameter of
    /// `p`'s name (dotty's `usedByDefaultGetter`).
    fn used_by_default_getter(&self, typer: &mut Typer, p: SymbolId, m: SymbolId) -> bool {
        let owner = typer.u.symbol(m).owner;
        let class = match typer.u.is_constructor(m) {
            true => owner.and_then(|c| typer.u.companion_module(c)).and_then(|o| typer.u.module_class(o)),
            false => owner,
        };
        let Some(class) = class else { return false };
        let name = typer.u.symbol(p).name.clone();
        let getter_prefix = format!("{}$default$", typer.u.symbol(m).name);
        let decls = typer.u.decls(class).unwrap_or_default();
        decls.into_iter().any(|d| {
            let getter = typer.u.symbol(d);
            let of_m = match typer.u.is_constructor(m) {
                true => getter.name.contains(CONSTRUCTOR_GETTER),
                false => getter.name.starts_with(&getter_prefix),
            };
            if !matches!(getter.name_kind, NameKind::DefaultGetter(_)) || !of_m {
                return false;
            }
            let mut params = getter.decls.clone();
            params.extend(typer.syms.param_clauses.get(&d).into_iter().flatten().flatten());
            params.into_iter().any(|q| typer.u.symbol(q).name == name && self.refs.contains(&q))
        })
    }
}

/// The text of warning `plain` on a parameter of `m`, which names `m` if it is an extension method
/// (dotty's `paramAddendum`).
fn param_text(typer: &Typer, m: SymbolId, plain: &str) -> String {
    match typer.syms.flags_of(m).is(f::EXTENSION_METHOD) {
        true => format!("{plain} in extension method {}", typer.u.symbol(m).name),
        false => plain.to_owned(),
    }
}

/// The part of the names of a constructor's default getters, `$lessinit$greater$default$1` or
/// `<init>$default$1`.
const CONSTRUCTOR_GETTER: &str = "init";

/// The warning on an unused explicit parameter.
const EXPLICIT: &str = "unused explicit parameter";

/// The warning on an unused implicit parameter.
const IMPLICIT: &str = "unused implicit parameter";
