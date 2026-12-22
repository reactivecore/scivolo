// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckUnused.scala
//! The members an import path offers to a reference (dotty's `hasAltMember`, `qtpe =:= prefix`).

use super::{CheckUnused, Scope};
use crate::Typer;
use tasty::{SymbolId, Type, TypeId};

impl CheckUnused {
    /// Whether import path type `qual` has an accessible member named `name` that is `sym` or an
    /// alias of it (dotty's `hasAltMember`).
    pub fn has_member(&self, typer: &mut Typer, qual: TypeId, name: &str, sym: SymbolId) -> bool {
        members(typer, qual, name).into_iter().any(|m| {
            if !self.is_accessible(typer, m) {
                return false;
            }
            if m == sym {
                return true;
            }
            let info = typer.u.info(m);
            let Type::Alias(target) = *typer.u.ty(info) else { return false };
            let dealiased = typer.u.dealias(target);
            typer.u.class_symbol(dealiased).or_else(|| typer.u.sym_of(dealiased)) == Some(sym)
        })
    }

    /// Whether import path type `qual` has an accessible member named `name` (dotty's
    /// `hasAltMemberNamed`).
    pub fn has_member_named(&self, typer: &mut Typer, qual: TypeId, name: &str) -> bool {
        members(typer, qual, name).into_iter().any(|m| self.is_accessible(typer, m))
    }

    /// Whether member `m` is accessible where the reference is: not private, or private to a class
    /// around it or to the companion of one.
    fn is_accessible(&self, typer: &mut Typer, m: SymbolId) -> bool {
        if !typer.u.symbol(m).is_private() {
            return true;
        }
        let Some(owner) = typer.u.symbol(m).owner else { return false };
        let companion = match typer.u.is_module_class(owner) {
            true => typer.u.companion_class(owner),
            false => typer.u.companion_module(owner).and_then(|o| typer.u.module_class(o)),
        };
        self.scopes.iter().any(|s| matches!(*s, Scope::Owner(o) if o == owner || Some(o) == companion))
    }
}

/// The symbol a reference to `s` stands for: an object for its class (dotty's `userSymbol`).
pub fn user_symbol(typer: &mut Typer, s: SymbolId) -> SymbolId {
    match typer.u.is_module_class(s) {
        true => typer.u.source_module(s).unwrap_or(s),
        false => s,
    }
}

/// The members named `name` of import path type `qual`, of a package also its subpackage.
fn members(typer: &mut Typer, qual: TypeId, name: &str) -> Vec<SymbolId> {
    let mut found = typer.type_members(qual, name);
    if let Type::Package(p) = *typer.u.ty(qual) {
        let full = format!("{}.{name}", typer.u.full_name(p));
        found.extend(typer.u.package(&full));
    }
    found
}

/// Whether import path type `qual` and reference prefix `prefix` are the same path (dotty's
/// `qtpe =:= prefix`): of the same object or package, or the same type.
pub fn same_site(typer: &mut Typer, qual: TypeId, prefix: TypeId) -> bool {
    let site = |typer: &mut Typer, t: TypeId| match *typer.u.ty(t) {
        Type::This(c) => typer.u.class_symbol(c).map(|c| user_symbol(typer, c)),
        _ => typer.import_site(t),
    };
    qual == prefix || site(typer, qual).is_some_and(|s| site(typer, prefix) == Some(s))
}
