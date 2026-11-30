// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Static forwarders to the methods of a top-level object, in the order of their names (dotty's
//! `genStaticForwardersFromModuleClass`).

use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{
    LocalIdent, LocalName, MemberFlags, MemberNamespace, MethodDef, OptimizerHints, ParamDef, Position, Tree,
    TreeKind, Version,
};
use syntax::ast::Span;
use tasty::SymbolId;
use tasty::tags::PRIVATE;

impl Gen<'_, '_> {
    /// Generates the static forwarders of class or trait `sym` to the methods of its companion
    /// object, none if that is a JS object (dotty's `genStaticForwardersForClassOrInterface`).
    pub fn gen_companion_forwarders(&mut self, sym: SymbolId, pos: &Position) -> Result<Vec<MethodDef>> {
        let companion = self.l.u.companion_module(sym).and_then(|m| self.l.u.module_class(m));
        match companion {
            Some(c) if !self.is_js_type(c) => self.gen_forwarders(c, pos),
            _ => Ok(Vec::new()),
        }
    }

    /// Generates the static forwarders to the methods of object class `module`, at `pos`, but to
    /// its native JS defs and their default getters, and to
    /// those named, by their `@targetName` if they have one, as a Scala static member of its
    /// companion class, its own or inherited (dotty's `staticNames`).
    pub fn gen_forwarders(&mut self, module: SymbolId, pos: &Position) -> Result<Vec<MethodDef>> {
        let statics = self.static_member_names(module);
        let mut out = Vec::new();
        for m in jvmgen::forwarded_methods(self.l, module) {
            let s = self.l.u.symbol(m);
            if statics.contains(s.target.as_ref().unwrap_or(&s.name)) || self.is_of_native_def(m) {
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
            let ptpe = self.ir_type(t)?;
            args.push(ParamDef { name: ident, original_name: None, ptpe, mutable: false, pos: pos.clone() });
        }
        let refs = args.iter().map(param_ref).collect();
        let receiver = Tree::new(TreeKind::LoadModule(self.class_name(module)?), pos.clone());
        let body = self.apply_method(receiver, m, refs, pos)?;
        let result_type = self.ir_type(&result)?;
        Ok(MethodDef {
            flags: MemberFlags::default().with_namespace(MemberNamespace::PublicStatic),
            name,
            original_name: self.original_name_of(m),
            args,
            result_type,
            body: Some(body),
            optimizer_hints: OptimizerHints::default(),
            version: Version::Unversioned,
            pos: pos.clone(),
        })
    }

    /// Lists the names of the Scala static members of the companion class of object class
    /// `module` and of its base classes (dotty's `isScalaStatic` members of `allMembers`).
    fn static_member_names(&mut self, module: SymbolId) -> Vec<String> {
        let Some(companion) = self.l.u.companion_class(module) else { return Vec::new() };
        let mut out = Vec::new();
        for base in self.l.u.linearization(companion) {
            for d in self.l.u.decls(base).unwrap_or_default() {
                let inherited_private = base != companion && self.l.u.symbol(d).flags.has(PRIVATE);
                if self.l.u.symbol(d).kind.is_term()
                    && !inherited_private
                    && self.l.u.is_annotated(d, tasty::defn::STATIC_ANNOT)
                {
                    out.push(self.l.u.symbol(d).name.clone());
                }
            }
        }
        out
    }

    /// Determines the names of the parameters of method `m`, of all its clauses, but its erased
    /// ones.
    pub fn param_names(&mut self, m: SymbolId) -> Vec<String> {
        let mut info = self.l.u.info(m);
        let mut out = Vec::new();
        loop {
            while let Some(p) = self.l.u.poly(info) {
                info = p.result;
            }
            let Some(method) = self.l.u.method(info) else { break };
            let (params, result) = (method.params.to_vec(), method.result);
            out.extend(params.into_iter().filter(|&(_, t)| !self.l.u.is_erased_param(t)).map(|(n, _)| n));
            info = result;
        }
        out.into_iter().map(|n| self.l.u.name(n).to_owned()).collect()
    }
}

/// Refers to parameter `p` at its position.
pub fn param_ref(p: &ParamDef) -> Tree {
    Tree::new(TreeKind::VarRef { name: p.name.name.clone(), tpe: p.ptpe.clone() }, p.pos.clone())
}
