// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! dotty's `checkOverride` for classes and type members overriding a class, an opaque type alias
//! or an abstract type.

use super::super::Typer;
use super::OverrideChecks;
use super::clauses::split_bounds;
use super::override_kinds::{INCOMPATIBLE, report_override_error};
use super::overriding_aliases::conforms_overridden;
use tasty::tags::OPAQUE;
use tasty::{Kind, SymbolId, Type};

impl OverrideChecks {
    /// Notes an error (E164) for each class or type member of `own`, the class's declarations,
    /// that overrides a class, an opaque type alias, or as a class an alias or an abstract type
    /// whose bounds it lies outside, as `class T` overriding `type T >: String`; and for each
    /// class the class inherits from two base classes neither deriving from the other, as `C` of
    /// `trait T { class C }` and `trait U { class C }` in `class C extends T, U`. Whether it
    /// noted one.
    pub fn type_overrides(&self, t: &mut Typer<'_>, own: &[SymbolId]) -> bool {
        let mut reported = false;
        let members: Vec<SymbolId> = own.iter().copied().filter(|&d| is_type_member(t, d)).collect();
        for d in members {
            let name = t.u.symbol(d).name.clone();
            for m in self.base_type_members(t, &name) {
                if let Some(reason) = self.type_override_error(t, d, m) {
                    report_override_error(t, self.site, (d, m), self.span, reason);
                    reported = true;
                    break;
                }
            }
        }

        let own_names: Vec<String> = own.iter().map(|&d| t.u.symbol(d).name.clone()).collect();
        for &b in &self.bases {
            let classes: Vec<SymbolId> =
                t.u.symbol(b).decls.iter().copied().filter(|&c| is_class_member(t, c)).collect();
            for d in classes {
                let name = t.u.symbol(d).name.clone();
                if own_names.contains(&name) {
                    continue;
                }
                let others = self.base_type_members(t, &name);
                let independent = |t: &mut Typer<'_>, m: SymbolId| {
                    let om = t.u.symbol(m).owner.expect("a member");
                    om != b && !t.u.derives_from(b, om) && !t.u.derives_from(om, b)
                };
                if let Some(m) =
                    others.into_iter().find(|&m| t.u.symbol(m).kind == Kind::Class && independent(t, m))
                {
                    let reason = "cannot be used here - class definitions cannot be overridden";
                    report_override_error(t, self.site, (d, m), self.span, reason);
                    return true;
                }
            }
        }
        reported
    }

    /// The non-private classes and type members named `name` of the base classes, nearest first.
    fn base_type_members(&self, t: &mut Typer<'_>, name: &str) -> Vec<SymbolId> {
        let mut found = Vec::new();
        for &b in &self.bases {
            let decls = t.u.symbol(b).decls.clone();
            found.extend(decls.into_iter().filter(|&m| t.u.symbol(m).name == name && is_type_member(t, m)));
        }
        found
    }

    /// The rule class or type member `d` breaks overriding class or type member `m`, if it
    /// breaks one.
    fn type_override_error(&self, t: &mut Typer<'_>, d: SymbolId, m: SymbolId) -> Option<&'static str> {
        if t.u.symbol(m).kind == Kind::Class {
            return Some("cannot be used here - class definitions cannot be overridden");
        }
        if t.u.symbol(m).flags.has(OPAQUE) {
            return Some("cannot be used here - opaque type aliases cannot be overridden");
        }
        if t.u.symbol(d).kind != Kind::Class {
            return None;
        }
        t.complete(m);
        let info = t.u.own_member_info(self.site, m);
        if matches!(*t.u.ty(info), Type::Alias(_)) {
            return Some("cannot be used here - classes can only override abstract types");
        }
        let this = t.u.intern_type(Type::This(self.site));
        let within = [this, self.site].into_iter().any(|prefix| {
            let info = t.u.own_member_info(prefix, m);
            let Some((lo, hi)) = split_bounds(t, info) else { return true };
            let class = t.u.intern_type(Type::Sym(Some(prefix), d));
            conforms_overridden(t, self.site, lo, class) && conforms_overridden(t, self.site, class, hi)
        });
        (!within && t.u.type_params(d).is_empty()).then_some(INCOMPATIBLE)
    }
}

/// Whether `s` is a non-private class or type member.
fn is_type_member(t: &Typer<'_>, s: SymbolId) -> bool {
    let sym = t.u.symbol(s);
    matches!(sym.kind, Kind::Class | Kind::Type) && !sym.is_private()
}

/// Whether `s` is a non-private class member.
fn is_class_member(t: &Typer<'_>, s: SymbolId) -> bool {
    t.u.symbol(s).kind == Kind::Class && !t.u.symbol(s).is_private()
}
