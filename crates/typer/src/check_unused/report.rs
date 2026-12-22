// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! The warnings on what no reference uses: private members, locals, pattern variables, unset
//! variables (dotty's `CheckUnused.warnings`, `UnusedSymbol`).

use super::exempt::{UNUSED, has_annotation, is_can_equal, is_effectively_private, is_serialization_support};
use super::{CheckUnused, Def};
use crate::Typer;
use syntax::ast::Span;
use syntax::ast::flags as f;
use syntax::config::Lint;
use syntax::diag::{Diagnostics, ErrorMessageId, Message, MessageId, Phase};
use tasty::SymbolId;

/// A warning of the check: where, its text, and the import it is on as dotty prints it.
pub struct Warning {
    pub span: Span,
    pub text: String,
    pub origin: Option<String>,
}

impl Warning {
    pub fn at(span: Span, text: &str) -> Warning {
        Warning { span, text: text.to_owned(), origin: None }
    }
}

impl CheckUnused {
    /// Reports what no reference uses, under the `-Wunused` choice of each kind, in the order of
    /// their positions, as warnings of dotty's phase after the pattern matcher (dotty's
    /// `reportUnused`, `warnings`).
    pub fn report(&self, typer: &mut Typer) {
        let mut out = Vec::new();
        for &d in &self.defs {
            if !has_annotation(typer, d.sym, UNUSED) {
                self.check_definition(typer, d, &mut out);
            }
        }
        if typer.lints.has(Lint::UnusedPatvars) {
            self.check_patvars(typer, &mut out);
        }
        if typer.lints.has(Lint::UnusedImports) {
            self.unused_imports(&mut out);
        }
        out.sort_by_key(|w| w.span.point());
        let id = MessageId { code: ErrorMessageId::UnusedSymbol, kind: "Unused Symbol", explained: false };
        let mut warnings = Diagnostics::default();
        for w in out {
            let message = Message { text: w.text, id: Some(id) };
            warnings.warning_at(w.span.start(), w.span.end(), w.span.point(), message);
            warnings.items.last_mut().expect("just reported").origin = w.origin;
        }
        warnings.items.iter_mut().for_each(|d| d.phase = Phase::PatternMatcher);
        typer.late.erasure.items.append(&mut warnings.items);
    }

    /// Checks definition `d` by what it is: a used variable for being set, an unused private
    /// member, parameter or local for not being used.
    fn check_definition(&self, typer: &mut Typer, d: Def, out: &mut Vec<Warning>) {
        let flags = typer.syms.flags_of(d.sym);
        if self.refs.contains(&d.sym) {
            self.check_unassigned(typer, d, out);
        } else if is_can_equal(typer, d.sym) {
        } else if is_effectively_private(typer, d.sym) {
            self.check_private(typer, d, out);
        } else if flags.is(f::PARAM) && !flags.is_one_of(f::GIVEN_OR_IMPLICIT) {
            self.check_param(typer, d, out);
        } else if flags.is(f::PARAM) {
            self.check_implicit(typer, d, out);
        } else if typer.u.is_local(d.sym) {
            self.check_local(typer, d, out);
        }
    }

    /// Warns about used variable `d` if it is never set, a local or a private one (dotty's
    /// `checkUnassigned`).
    fn check_unassigned(&self, typer: &mut Typer, d: Def, out: &mut Vec<Warning>) {
        let flags = typer.syms.flags_of(d.sym);
        if !flags.is(f::MUTABLE) {
            return;
        }
        if typer.u.is_local(d.sym) {
            if typer.lints.has(Lint::UnusedLocals) && !self.assigned.contains(&d.sym) {
                out.push(Warning::at(d.span, UNSET_LOCAL));
            }
        } else if typer.lints.has(Lint::UnusedPrivates)
            && is_effectively_private(typer, d.sym)
            && !self.is_mutated(typer, d.sym)
        {
            out.push(Warning::at(d.span, UNSET_PRIVATE));
        }
    }

    /// Warns about unused private member `d` but a synthetic member, a case class's field, a
    /// method of Java serialization or one quieted (dotty's `checkPrivate`).
    fn check_private(&self, typer: &mut Typer, d: Def, out: &mut Vec<Warning>) {
        let flags = typer.syms.flags_of(d.sym);
        let exempt = flags.is_one_of(f::SYNTHETIC.or(f::CASE_ACCESSOR).or(f::SELF_NAME))
            || typer.u.symbol(d.sym).is_synthetic()
            || typer.u.is_constructor(d.sym)
            || is_serialization_support(typer, d.sym)
            || self.nowarn.contains(&d.sym);
        if !typer.lints.has(Lint::UnusedPrivates) || exempt {
            return;
        }
        let text = match flags.is(f::MUTABLE) && self.is_mutated(typer, d.sym) {
            true => "private variable was mutated but not read",
            false => "unused private member",
        };
        out.push(Warning::at(d.span, text));
    }

    /// Warns about unused local `d` but a synthetic one (dotty's `checkLocal`).
    fn check_local(&self, typer: &mut Typer, d: Def, out: &mut Vec<Warning>) {
        let flags = typer.syms.flags_of(d.sym);
        let synthetic = flags.is(f::SYNTHETIC) || typer.u.symbol(d.sym).is_synthetic();
        if !typer.lints.has(Lint::UnusedLocals) || synthetic || self.nowarn.contains(&d.sym) {
            return;
        }
        let text = match flags.is(f::MUTABLE) && self.assigned.contains(&d.sym) {
            true => "local variable was mutated but not read",
            false => "unused local definition",
        };
        out.push(Warning::at(d.span, text));
    }

    /// Warns about each unused pattern variable that is local or private, once per position;
    /// about a used `var` of a pattern that is never set (dotty's `checkPatvars`).
    fn check_patvars(&self, typer: &mut Typer, out: &mut Vec<Warning>) {
        let mut starts: Vec<u32> = self.pats.iter().map(|p| p.span.start()).collect();
        starts.sort_unstable();
        starts.dedup();
        for start in starts {
            let group: Vec<Def> = self.pats.iter().copied().filter(|p| p.span.start() == start).collect();
            let syms: Vec<SymbolId> = group.iter().map(|p| p.sym).collect();
            if syms.iter().any(|&s| has_annotation(typer, s, UNUSED)) {
                continue;
            }
            if !syms.iter().any(|s| self.refs.contains(s)) {
                let reported = syms.iter().all(|&s| {
                    (typer.u.is_local(s) || typer.u.symbol(s).is_private()) && !self.nowarn.contains(&s)
                });
                if reported {
                    out.push(Warning::at(group[0].span, "unused pattern variable"));
                }
                continue;
            }
            let sym = group[0].sym;
            if typer.syms.flags_of(sym).is(f::MUTABLE) && !self.assigned.contains(&sym) {
                match typer.u.is_local(sym) {
                    true => out.push(Warning::at(group[0].span, UNSET_LOCAL)),
                    false if typer.u.symbol(sym).is_private() => {
                        out.push(Warning::at(group[0].span, UNSET_PRIVATE))
                    }
                    false => {}
                }
            }
        }
    }

    /// Whether member variable `s` is assigned or its setter used (dotty's `isMutated`).
    fn is_mutated(&self, typer: &mut Typer, s: SymbolId) -> bool {
        if self.assigned.contains(&s) {
            return true;
        }
        let Some(owner) = typer.u.symbol(s).owner else { return false };
        let setter = format!("{}_=", typer.u.symbol(s).name);
        typer.u.decls_named(owner, setter.as_str()).iter().any(|m| self.refs.contains(m))
    }
}

/// The warning on a local variable never set.
const UNSET_LOCAL: &str = "unset local variable, consider using an immutable val instead";

/// The warning on a private variable never set.
const UNSET_PRIVATE: &str = "unset private variable, consider using an immutable val instead";
