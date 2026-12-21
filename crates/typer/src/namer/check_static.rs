// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/CheckStatic.scala
//! `@static` members (dotty's `CheckStatic`), kept members of their objects.

use crate::defn::STATIC_ANNOT;
use crate::typer::Typer;
use crate::typer::errors::static_overriding_non_static;
use syntax::ast::NodeId;
use syntax::ast::flags as f;
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Checks the unit's `@static` members once the annotations of all its files are typed, as the
    /// fields before one may be in a file after the first that uses it.
    pub fn check_static_members(&mut self) {
        for (sym, annot) in std::mem::take(&mut self.syms.static_members) {
            self.check_static(sym, annot);
        }
    }

    /// Refuses `@static` member `sym`, annotated by `annot`, where `CheckStatic` rejects it; E132
    /// where it overrides or implements a member of a base class.
    fn check_static(&mut self, sym: SymbolId, annot: NodeId) {
        let span = self.ast.span(annot);
        let owner = self.u.symbol(sym).owner.expect("a member");
        let companion = if self.u.is_module_class(owner) { self.u.companion_class(owner) } else { None };
        let Some(companion) = companion else {
            return self.unsupported_at(span, "@static outside an object with a companion class");
        };
        if !self.u.is_static_owner(owner) {
            return self.unsupported_at(span, "@static in an object that is not static");
        }
        let name = self.u.symbol(sym).name.clone();
        let flags = self.syms.flags.get(&sym).copied().unwrap_or_default();
        let is_field = |t: &Self, d: SymbolId| t.u.symbol(d).kind == Kind::Val;
        let decls = self.u.symbol(owner).decls.clone();
        let field_after = is_field(self, sym)
            && decls
                .iter()
                .take_while(|&&d| d != sym)
                .any(|&d| is_field(self, d) && !self.is_scala_static(d));
        let in_companion = !self.class_members(companion, &name).is_empty();
        let site = crate::defn::type_ref(self.u, owner);
        let overridden = self.super_members(owner, &name);
        let overrides = overridden.into_iter().any(|m| self.same_member(site, sym, m));
        let trait_var = flags.is(f::MUTABLE) && self.u.symbol(companion).flags.has(tasty::tags::TRAIT);
        if flags.is(f::LAZY) || in_companion || trait_var || field_after {
            self.unsupported_at(span, "@static member CheckStatic rejects");
        } else if overrides {
            let at = self.syms.def_trees.get(&sym).map_or(span, |&d| self.ast.span(d).focus());
            self.error_at(at, static_overriding_non_static());
        }
    }

    /// Whether member `s` is annotated `@static` (dotty's `isScalaStatic`).
    pub fn is_scala_static(&self, s: SymbolId) -> bool {
        self.u.has_recorded_annotation(s, STATIC_ANNOT)
    }
}
