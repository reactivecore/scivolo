// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/GenNativeExports.scala
//! `@exported` methods and `@exportAccessors` values of objects: extern functions calling them,
//! arguments boxed and result unboxed (nscplugin's `genTopLevelExports`).

use super::Gen;
use super::attrs::canonical;
use crate::phases::getters::{is_const_final, is_setter};
use crate::symbols::has;
use crate::{Result, unsupported};
use names::name_kinds::SETTER_SUFFIX;
use nir::sig::Sig;
use nir::{Attr, Defn, DefnKind, Type, Val};
use syntax::ast::Span;
use tasty::tags::{FIELDaccessor, LAZY, MUTABLE, PRIVATE, PROTECTED};
use tasty::{Kind, SymbolId};
use typer::tpd::{TNodeId, Template, Tree};

const EXPORTED: &str = "scala.scalanative.unsafe.exported";
const EXPORT_ACCESSORS: &str = "scala.scalanative.unsafe.exportAccessors";

impl Gen<'_, '_> {
    /// Generates the extern functions of the `@exported` methods and `@exportAccessors` values
    /// of class `td`, symbol `owner` (nscplugin's `genTopLevelExports`): one per method, named by
    /// the annotation's argument or the method's extern name; a getter per value and a setter
    /// per `var`, named by the annotation's arguments or `get_` and `set_` and the value's extern
    /// name; a `lazy val` and a constant `final val` count as methods. Refuses, as Scala Native,
    /// those of a class or trait, those not public, a value annotated `@exported` and a method
    /// annotated `@exportAccessors` only.
    pub fn gen_exports(&mut self, td: TNodeId, owner: SymbolId) -> Result<()> {
        let Some(Template { body, .. }) = self.l.tpd.class_template(td) else { return Ok(()) };
        for &stat in self.l.tpd.items(body).to_vec().iter() {
            let (Tree::DefDef { .. } | Tree::ValDef { .. }) = self.l.tpd.tree(stat) else { continue };
            let Some(m) = self.l.tpd.sym(stat) else { continue };
            if is_setter(self.l, m) {
                continue;
            }
            let exported = self.l.u.is_annotated(m, EXPORTED);
            let accessors = self.l.u.is_annotated(m, EXPORT_ACCESSORS);
            if !exported && !accessors {
                continue;
            }

            let span = self.l.tpd.span(stat);
            let value = self.l.u.symbol(m).kind == Kind::Val || has(self.l.u, m, FIELDaccessor);
            let value = value && !has(self.l.u, m, LAZY) && !is_const_final(self.l, m);
            let field = matches!(self.l.tpd.tree(stat), Tree::ValDef { .. });
            if !self.l.u.is_static_module(owner) {
                return unsupported(span, "@exported members of a class or trait");
            }
            if field || has(self.l.u, m, PRIVATE) || has(self.l.u, m, PROTECTED) {
                return unsupported(span, "@exported members that are not public");
            }
            match (value, accessors) {
                (true, true) => self.gen_accessor_exports(owner, m, span)?,
                (true, false) => return unsupported(span, "@exported values, which need @exportAccessors"),
                (false, _) if !exported => return unsupported(span, "@exportAccessors of a method"),
                (false, _) => {
                    let given = self.l.u.annotation_literals(m, EXPORTED).first().cloned().flatten();
                    let id = match given {
                        Some(id) => id,
                        None => self.extern_id(m, span)?,
                    };
                    let defn = self.gen_export(owner, m, id, span)?;
                    self.defns.push(defn);
                }
            }
        }
        Ok(())
    }

    /// Generates the extern getter of `@exportAccessors` value `getter` of object `owner` and,
    /// for a `var`, its extern setter.
    fn gen_accessor_exports(&mut self, owner: SymbolId, getter: SymbolId, span: Span) -> Result<()> {
        let names = self.l.u.annotation_literals(getter, EXPORT_ACCESSORS);
        let id = self.extern_id(getter, span)?;
        let name =
            |i: usize, prefix: &str| names.get(i).cloned().flatten().unwrap_or(format!("{prefix}{id}"));
        let defn = self.gen_export(owner, getter, name(0, "get_"), span)?;
        self.defns.push(defn);
        if !has(self.l.u, getter, MUTABLE) {
            return Ok(());
        }

        let setter_name = format!("{}{SETTER_SUFFIX}", self.l.u.symbol(getter).name);
        let setters = self.l.u.decls_named(owner, &setter_name);
        let Some(setter) = setters.into_iter().find(|&s| is_setter(self.l, s)) else {
            return unsupported(span, "@exportAccessors of a var without a setter");
        };
        let defn = self.gen_export(owner, setter, name(1, "set_"), span)?;
        self.defns.push(defn);
        Ok(())
    }

    /// Generates the extern function of C name `id` calling method `m` of object `owner`.
    fn gen_export(&mut self, owner: SymbolId, m: SymbolId, id: String, span: Span) -> Result<Defn> {
        let ty = self.extern_call_sig(m, span)?;
        let Type::Function(params, ret) = self.pool.ty(ty).clone() else { unreachable!("a method type") };
        let orig_params = self.param_types(m);
        let saved = self.at_span(span);
        let body = self.closure_body(|g| {
            let params: Vec<_> = params.iter().map(|&t| g.param(t)).collect();
            let entry = g.fresh();
            g.label(entry, params.clone());
            let mut args = Vec::new();
            for (p, &orig) in params.iter().zip(&orig_params) {
                let v = g.val(Val::Local(p.id, p.ty));
                args.push(g.extern_result(orig, v));
            }
            let module = g.gen_module(owner);
            let result = g.call_method(m, true, module, args);
            let result = g.extern_arg(ret, result);
            g.ret(result);
        });
        let pos = self.m.pos;
        self.m.pos = saved;
        let class = self.type_name(owner);
        let name = self.pool.member(class, &Sig::Extern(id));
        let attrs = canonical(vec![Attr::NoInline, Attr::Extern { blocking: false }]);
        Ok(Defn { name, attrs, pos, kind: DefnKind::Define { ty, body } })
    }
}
