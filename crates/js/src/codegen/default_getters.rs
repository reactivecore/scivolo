// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The default arguments of a method JS calls, also those it inherits from the methods it
//! overrides.

use super::Gen;
use names::name_kinds::DEFAULT_GETTER;
use tasty::tags::{HASDEFAULT, PRIVATE};
use tasty::{Kind, SymbolId, Type};

impl Gen<'_, '_> {
    /// Tells whether method `m` has a parameter with a default argument, or overrides a method
    /// that has one (dotty's `hasDefaultParams`); an exporter of this run if it has the exporter
    /// of a default getter (the `HasDefaultParams` dotty gives it but does not pickle).
    pub fn has_default_params(&mut self, m: SymbolId) -> bool {
        let own = |g: &mut Self, d: SymbolId| {
            let params = g.l.u.decls(d).unwrap_or_default();
            params.iter().any(|&p| g.l.u.symbol(p).flags.has(HASDEFAULT))
        };
        if own(self, m) || self.has_default_getter_exporters(m) {
            return true;
        }
        let Some(owner) = self.l.u.symbol(m).owner.filter(|&o| self.l.u.is_class(o)) else { return false };
        if self.l.u.is_constructor(m) {
            return false;
        }
        let name = self.l.u.symbol(m).name.clone();
        let site = self.l.u.intern_type(Type::Sym(None, owner));
        let site = self.l.u.intern_type(Type::This(site));
        for base in self.l.u.linearization(owner).into_iter().skip(1) {
            for d in self.l.u.decls_named(base, &name) {
                let s = self.l.u.symbol(d);
                if s.kind == Kind::Def
                    && !s.flags.has(PRIVATE)
                    && self.l.u.info_matches(site, m, d)
                    && own(self, d)
                {
                    return true;
                }
            }
        }
        false
    }

    /// Tells whether `m` is an exporter of this run whose class has the exporter of one of its
    /// default getters.
    fn has_default_getter_exporters(&mut self, m: SymbolId) -> bool {
        if !self.is_exporter(m) || self.l.u.symbol(m).tree.is_some() {
            return false;
        }
        let Some(owner) = self.l.u.symbol(m).owner else { return false };
        let prefix = format!("{}{DEFAULT_GETTER}", self.l.u.symbol(m).name);
        let decls = &self.l.u.symbol(owner).decls;
        decls.iter().any(|&d| self.l.u.symbol(d).name.starts_with(&prefix))
    }

    /// Finds the default getter named `name` among the members of class `target`, inherited ones
    /// too (dotty's `defaultGetterDenot`).
    pub fn default_getter_member(&mut self, target: SymbolId, name: &str) -> Option<SymbolId> {
        self.l.u.member(target, name).first().copied()
    }
}
