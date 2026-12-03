// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//   compiler/src/dotty/tools/dotc/transform/ParamForwarding.scala
//! dotty's "cannot override val parameter" check of `checkOverride` (case 1.12).

use super::super::Typer;
use super::override_kinds::located;
use super::result_types::is_checked_term;
use super::{OverrideChecks, overridable};
use crate::pickle::super_param_aliases;
use crate::tpd::Template;
use syntax::ast::Span;
use syntax::config::{Migration, Severity};
use tasty::tags::{MUTABLE, PARAMalias, PARAMsetter, TRACKED};
use tasty::{Kind, SymbolId};

impl OverrideChecks {
    /// Reports each member of `own`, the class's declarations, overriding a class's `val`
    /// parameter it is not the forwarded accessor of, the first such of the base classes in
    /// linearization order, as `override val x: X = x2` in
    /// `class Evil(x1: X, x2: X) extends Z(x1)` over `val x` of `class Z(val x: X)`: an error from
    /// `-source future` on, else a warning (dotty's `checkOverride` case 1.12).
    pub fn val_parameter_overrides(&self, t: &mut Typer<'_>, own: &[SymbolId]) {
        let Some(severity) = Migration::OverrideValParameter.severity(t.source_version) else { return };
        for &d in own {
            let s = t.u.symbol(d);
            if s.is_private() || s.flags.has(TRACKED) || !is_checked_term(t, d) {
                continue;
            }
            let name = s.name.clone();
            let found = self.bases.iter().find_map(|&b| {
                let candidates = overridable(t.u, b, &name);
                candidates.into_iter().find(|&m| {
                    t.complete(m);
                    t.same_member(self.site, d, m)
                        && is_param_accessor(t, m)
                        && !is_inherited_accessor(t, d, m)
                })
            });
            let Some(m) = found else { continue };
            let at = member_point(t, d).unwrap_or(self.span);
            let msg = format!("cannot override val parameter {}", located(t, m));
            match severity {
                Severity::Error => t.refchecks_errors.push((at, msg.into())),
                Severity::Warning => t.warning_at(at, msg),
            }
        }
    }
}

/// Whether `s` is a parameter accessor of a class (dotty's `ParamAccessor`).
fn is_param_accessor(t: &Typer<'_>, s: SymbolId) -> bool {
    let sym = t.u.symbol(s);
    sym.flags.has(PARAMsetter) || sym.kind == Kind::Param && sym.owner.is_some_and(|o| t.u.is_class(o))
}

/// Whether parameter accessor `member` forwards to `other` through the parameter accessors of the
/// same name of its superclasses (dotty's `isInheritedAccessor`).
fn is_inherited_accessor(t: &mut Typer<'_>, member: SymbolId, other: SymbolId) -> bool {
    let mut current = member;
    while is_param_accessor(t, current) {
        let Some(next) = inherited_accessor(t, current) else { return false };
        if next == other {
            return true;
        }
        current = next;
    }
    false
}

/// The parameter accessor of the superclass of `sym`'s class that `sym` forwards to (dotty's
/// `ParamForwarding.inheritedAccessor`).
fn inherited_accessor(t: &mut Typer<'_>, sym: SymbolId) -> Option<SymbolId> {
    let owner = t.u.symbol(sym).owner?;
    let name = t.u.symbol(sym).name.clone();
    superclass_accessor(t, owner, &name)
}

/// The parameter accessor named `name` of the superclass of class `class`: the non-private one,
/// or, for a private one flagged `PARAMalias`, the one it forwards to; an alias that lowering an
/// earlier REPL input unentered counts.
fn superclass_accessor(t: &mut Typer<'_>, class: SymbolId, name: &str) -> Option<SymbolId> {
    let first = t.u.parents(class).first().copied()?;
    let superclass = t.u.class_symbol(first).filter(|&c| !t.u.is_trait(c))?;
    let accessor = |t: &Typer<'_>, c| is_param_accessor(t, c) && !t.u.symbol(c).flags.has(MUTABLE);
    let named = t.u.decls_named(superclass, name).into_iter().find(|&c| accessor(t, c));
    let unentered = || {
        let alias = |&&s: &&SymbolId| t.u.symbol(s).owner == Some(superclass) && t.u.symbol(s).name == name;
        t.syms.super_param_aliases.iter().find(alias).copied()
    };
    let candidate = named.or_else(unentered)?;
    let flags = t.u.symbol(candidate).flags;
    match t.u.symbol(candidate).is_private() {
        false => Some(candidate),
        true if flags.has(PARAMalias) => superclass_accessor(t, superclass, name),
        true => None,
    }
}

impl Typer<'_> {
    /// Flags `PARAMalias` the private parameter accessors class template `template` passes on to
    /// the superclass parameters of the same name, as `x` in `class C(x: Int) extends A(x)`
    /// (dotty's `forwardParamAccessors`, which flags them `SuperParamAlias`).
    pub fn record_super_param_aliases(&mut self, template: &Template) {
        for (_, alias) in super_param_aliases(self.u, &self.tpd, template) {
            let flags = self.u.symbol(alias).flags.with(PARAMalias);
            self.u.set_flags(alias, flags);
            self.syms.super_param_aliases.insert(alias);
        }
    }
}

/// The point of the name of declaration `d`'s definition.
fn member_point(t: &Typer<'_>, d: SymbolId) -> Option<Span> {
    let tree = t.syms.def_trees.get(&d).or_else(|| t.syms.param_trees.get(&d))?;
    let point = t.ast.span(*tree).point();
    Some(Span::new(point, point, point))
}
