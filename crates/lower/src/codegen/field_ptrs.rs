// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenExpr.scala
//! Addresses of fields (nscplugin's `classFieldRawPtr` and `genClassFieldRawPtr`).

use super::Gen;
use crate::symbols::has;
use crate::{Result, unsupported};
use nir::{Op, ValId};
use syntax::ast::Span;
use syntax::ast::constant::Constant;
use tasty::SymbolId;
use tasty::tags::{ABSTRACT, FIELDaccessor, LAZY, MUTABLE, STATIC};
use typer::tpd::{TNodeId, Tree};

impl Gen<'_, '_> {
    /// The address of the field selection `t` (nscplugin's `classFieldRawPtr`).
    pub fn gen_field_ptr(&mut self, t: TNodeId) -> Result<ValId> {
        let span = self.l.tpd.span(t);
        let (Tree::Select { qualifier, .. }, Some(f)) = (self.l.tpd.tree(t).clone(), self.l.tpd.sym(t))
        else {
            return unsupported(span, "the address of a value that is not a field");
        };
        let obj = self.gen_expr(qualifier)?;
        let name = self.field_name(f);
        Ok(self.emit(Op::Field { obj, name }))
    }

    /// `classFieldRawPtr(target, "name")`: the address of mutable field `name` of `target`
    /// (nscplugin's `genClassFieldRawPtr`).
    pub fn gen_class_field_raw_ptr(&mut self, target: TNodeId, field: TNodeId, span: Span) -> Result<ValId> {
        let Tree::Literal { value: Constant::String(units) } = self.l.tpd.tree(field) else {
            return unsupported(span, "`classFieldRawPtr` of a field name that is no literal");
        };
        let name = String::from_utf16_lossy(units);
        let tpe = self.l.u.widen(self.l.tpd.tpe(target));
        let Some(class) = self.l.u.class_symbol(tpe) else {
            return unsupported(span, "`classFieldRawPtr` of a value that is no class instance");
        };
        let mut bases = self.l.u.linearization(class);
        if bases.first() != Some(&class) {
            bases.insert(0, class);
        }
        let mut found = None;
        for &base in &bases {
            let decls = self.l.u.decls(base).unwrap_or_default();
            let named: Vec<SymbolId> =
                decls.into_iter().filter(|&d| self.l.u.symbol(d).name == name).collect();
            found =
                found.or_else(|| named.iter().copied().find(|&d| self.is_field(d) || self.is_library_var(d)));
            let immutable_accessor = base != class
                && named.iter().any(|&d| has(self.l.u, d, FIELDaccessor) && !has(self.l.u, d, MUTABLE));
            if immutable_accessor {
                return unsupported(span, format!("the address of immutable field {name}"));
            }
        }
        let Some(f) = found else {
            return unsupported(span, format!("`classFieldRawPtr` of {name}, no field of the unit"));
        };
        if !has(self.l.u, f, MUTABLE) {
            return unsupported(span, format!("the address of immutable field {name}"));
        }
        if has(self.l.u, f, STATIC) {
            return unsupported(span, format!("`classFieldRawPtr` of static field {name}"));
        }
        let obj = self.gen_expr(target)?;
        let name = self.field_name(f);
        Ok(self.emit(Op::Field { obj, name }))
    }

    /// Whether `v` is a variable of a library class that is neither abstract nor a trait, a field.
    fn is_library_var(&self, v: SymbolId) -> bool {
        let s = self.l.u.symbol(v);
        let concrete = s.owner.is_some_and(|c| !has(self.l.u, c, ABSTRACT) && !self.l.u.is_trait(c));
        s.tree.is_some()
            && s.kind == tasty::Kind::Val
            && has(self.l.u, v, MUTABLE)
            && !has(self.l.u, v, LAZY)
            && concrete
    }
}
