// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Static forwarders to the methods of a top-level object, in the order of their names (dotty's
//! `genStaticForwardersFromModuleClass`).

use super::encode::ir_type;
use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{
    LocalIdent, LocalName, MemberFlags, MemberNamespace, MethodDef, OptimizerHints, ParamDef, Position, Tree,
    TreeKind, Version,
};
use syntax::ast::Span;
use tasty::SymbolId;
use tasty::tags::STATIC;

impl Gen<'_, '_> {
    /// Generates the static forwarders to the methods of object class `module`, at `pos`, but to
    /// those named as a static member of its companion class (dotty's `staticNames`).
    pub fn gen_forwarders(&mut self, module: SymbolId, pos: &Position) -> Result<Vec<MethodDef>> {
        let companion = self.l.u.companion_class(module);
        let decls = companion.and_then(|c| self.l.u.decls(c).ok()).unwrap_or_default();
        let statics: Vec<String> = decls
            .into_iter()
            .filter(|&d| self.l.u.symbol(d).kind.is_term() && self.l.u.symbol(d).flags.has(STATIC))
            .map(|d| self.l.u.symbol(d).name.clone())
            .collect();
        let mut out = Vec::new();
        for m in jvmgen::forwarded_methods(self.l, module) {
            if statics.contains(&self.l.u.symbol(m).name) {
                continue;
            }
            let outer = std::mem::take(&mut self.locals);
            let forwarder = self.gen_forwarder(module, m, pos);
            self.locals = outer;
            out.push(forwarder?);
        }
        Ok(out)
    }

    fn gen_forwarder(&mut self, module: SymbolId, m: SymbolId, pos: &Position) -> Result<MethodDef> {
        let name = self.method_ident(m, pos)?;
        let (types, result) = self.l.u.erased_method(m);
        let names = self.param_names(m);
        if names.len() != types.len() {
            return unsupported(Span::NONE, "a forwarder to a method of other parameters than its type's");
        }
        let mut args = Vec::new();
        for (n, t) in names.iter().zip(&types) {
            let local = ir(LocalName::new(self.locals.fresh(Some(&tasty::encode(n)))))?;
            let ident = LocalIdent { name: local, pos: pos.clone() };
            let ptpe = ir_type(t)?;
            args.push(ParamDef { name: ident, original_name: None, ptpe, mutable: false, pos: pos.clone() });
        }
        let refs = args.iter().map(param_ref).collect();
        let receiver = Tree::new(TreeKind::LoadModule(self.class_name(module)?), pos.clone());
        let body = self.apply_method(receiver, m, refs, pos)?;
        Ok(MethodDef {
            flags: MemberFlags::default().with_namespace(MemberNamespace::PublicStatic),
            name,
            original_name: self.original_name_of(m),
            args,
            result_type: ir_type(&result)?,
            body: Some(body),
            optimizer_hints: OptimizerHints::default(),
            version: Version::Unversioned,
            pos: pos.clone(),
        })
    }

    /// Determines the names of the parameters of method `m`, of all its clauses.
    pub fn param_names(&mut self, m: SymbolId) -> Vec<String> {
        let mut info = self.l.u.info(m);
        if let Some(p) = self.l.u.poly(info) {
            info = p.result;
        }
        let mut out = Vec::new();
        while let Some(method) = self.l.u.method(info) {
            out.extend(method.params.iter().map(|&(n, _)| n));
            info = method.result;
        }
        out.into_iter().map(|n| self.l.u.name(n).to_owned()).collect()
    }
}

/// Refers to parameter `p` at its position.
pub fn param_ref(p: &ParamDef) -> Tree {
    Tree::new(TreeKind::VarRef { name: p.name.name.clone(), tpe: p.ptpe.clone() }, p.pos.clone())
}
