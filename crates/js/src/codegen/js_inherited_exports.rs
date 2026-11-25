// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSExportsGen.scala
//! The exporters a Scala class declares or inherits that its JS members dispatch to (dotty's
//! `allExports`, `newlyDeclaredExports` and the alternatives of `genMemberExport`).

use super::js_exports::Members;
use super::{Gen, unsupported};
use lower::{METHOD_EXPORT_PREFIX, PROP_EXPORT_PREFIX, Result};
use names::name_kinds::DEFAULT_GETTER;
use syntax::ast::Span;
use tasty::{Kind, SymbolId};

impl Gen<'_, '_> {
    /// Determines the exporters of Scala class `class` of members `members`, the last defined of
    /// it first, then those it inherits from its base classes and traits that none overrides; a
    /// mixin forwarder is not one. Refuses an inherited exporter of a class of another unit.
    pub fn class_exporters(&mut self, class: SymbolId, members: &Members) -> Result<Members> {
        let own = members.iter().rev().copied().filter(|&(m, _)| self.is_exporter(m));
        let mut out: Members = own.filter(|&(m, _)| self.l.mixed_in_from(m).is_none()).collect();
        for base in self.l.u.linearization(class).into_iter().skip(1) {
            for d in self.l.u.symbol(base).decls.clone() {
                if !self.is_exporter(d) || self.l.mixed_in_from(d).is_some() || self.overridden(d, &out) {
                    continue;
                }
                let Some(def) = self.definition(base, d) else {
                    return unsupported(Span::NONE, "a JS export inherited from another unit on Scala.js");
                };
                out.push((d, def));
            }
        }
        Ok(out)
    }

    /// Tells whether the exported name of exporter `m` is declared by the superclass of `class`
    /// with the same signature, whose JS member dispatches to it (dotty's
    /// `newlyDeclaredExports`).
    pub fn exported_by_superclass(&mut self, class: SymbolId, m: SymbolId) -> bool {
        let first = self.l.u.parents(class).first().and_then(|&p| self.l.u.class_symbol(p));
        let Some(superclass) = first.filter(|&c| !self.l.u.is_trait(c)) else { return false };
        let name = self.l.u.symbol(m).name.clone();
        let sig = self.l.u.erased_method(m);
        let bases = self.l.u.linearization(superclass);
        bases.into_iter().any(|b| {
            let decls = self.l.u.decls_named(b, &name);
            decls.into_iter().any(|d| self.l.u.erased_method(d) == sig)
        })
    }

    /// Tells whether exporter `m` is overridden by one of `exporters`: of its name and signature.
    fn overridden(&mut self, m: SymbolId, exporters: &Members) -> bool {
        let (name, sig) = (self.l.u.symbol(m).name.clone(), self.l.u.erased_method(m));
        exporters.iter().any(|&(e, _)| self.l.u.symbol(e).name == name && self.l.u.erased_method(e) == sig)
    }

    /// Finds the definition of member `m` of class `base` of the unit.
    fn definition(&mut self, base: SymbolId, m: SymbolId) -> Option<typer::tpd::TNodeId> {
        let td = *self.unit_classes.get(&base)?;
        let template = self.l.tpd.class_template(td)?;
        self.l.tpd.items(template.body).iter().copied().find(|&t| self.l.tpd.sym(t) == Some(m))
    }

    /// Tells whether method `m` is an exporter (dotty's `isExportName`).
    pub fn is_exporter(&self, m: SymbolId) -> bool {
        let name = &self.l.u.symbol(m).name;
        self.l.u.symbol(m).kind == Kind::Def
            && (name.starts_with(METHOD_EXPORT_PREFIX) || name.starts_with(PROP_EXPORT_PREFIX))
            && !name.contains(DEFAULT_GETTER)
    }
}
