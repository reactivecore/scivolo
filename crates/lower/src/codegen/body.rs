// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenStat.scala
//! Methods: their names, signatures and bodies (nscplugin's `genMethod` and
//! `genMethodBody`).

use super::Gen;
use super::attrs::canonical;
use super::dead::remove_dead_blocks;
use super::linktime::RESOLVED_AT_LINKTIME;
use super::method::Method;
use crate::symbols::{has, is_extern, is_java_static};
use crate::{Result, unsupported};
use nir::{Attr, Body, Defn, DefnKind, LexicalScope, Op, Param, Type, Val, ValId};
use syntax::ast::Span;
use tasty::SymbolId;
use tasty::tags::{FIELDaccessor, INLINE};
use typer::tpd::{Clauses, TNodeId, Tree};

/// The body of a method nscplugin generates inline at its calls.
const INTRINSIC_MARKER: &str = "scala.scalanative.runtime.package$.intrinsic";

impl Gen<'_, '_> {
    pub fn gen_method(&mut self, dd: TNodeId) -> Result<Defn> {
        let sym = self.l.tpd.sym(dd).expect("a method definition's symbol");
        let Tree::DefDef { paramss, rhs, .. } = *self.l.tpd.tree(dd) else { unreachable!("a method") };
        self.check_method(sym, self.l.tpd.span(dd))?;
        let pos = self.pos_or(self.l.tpd.span(dd), self.no_pos);
        if self.l.u.is_annotated(sym, RESOLVED_AT_LINKTIME) {
            return self.gen_linktime_resolved(dd, sym, pos);
        }
        let name = self.method_name(sym);
        let ty = self.method_sig(sym, false);
        let inline = has(self.l.u, sym, FIELDaccessor)
            || self.l.bridges.contains(&sym)
            || self.l.lazies.local_accessors.contains(&sym);
        let mut attrs = if inline { vec![Attr::AlwaysInline] } else { Vec::new() };
        if self.is_final_method(sym) {
            attrs.push(Attr::Final);
        }
        let mut attrs = self.method_attrs(self.l.mixin.forwarders.get(&sym).copied().unwrap_or(sym), attrs);
        let Some(rhs) = rhs else {
            return Ok(Defn { name, attrs, pos, kind: DefnKind::Declare { ty } });
        };
        let callee = if let Tree::Apply { fun, .. } = *self.l.tpd.tree(rhs) { fun } else { rhs };
        if self.l.tpd.sym(callee).is_some_and(|s| self.l.u.full_name(s) == INTRINSIC_MARKER) {
            attrs = canonical(attrs.into_iter().chain([Attr::NoOpt, Attr::NoInline]).collect());
        }
        let first_scope = if self.is_block_body(rhs) { -1 } else { 0 };
        self.m = Method::new(Some(sym), first_scope, pos);
        let rhs_pos = self.pos_or(self.l.tpd.span(rhs), pos);
        self.m.scopes.push(LexicalScope { id: 0, parent: 0, pos: rhs_pos });
        self.m.pos = rhs_pos;
        let (body, uses) = self.gen_method_body(sym, paramss, rhs)?;
        if !uses.is_empty() {
            attrs = canonical(attrs.into_iter().chain(uses).collect());
        }
        Ok(Defn { name, attrs, pos, kind: DefnKind::Define { ty, body } })
    }

    /// Fails for a method the lowering cannot define yet.
    fn check_method(&mut self, sym: SymbolId, span: Span) -> Result<()> {
        if has(self.l.u, sym, INLINE) {
            return unsupported(span, "inline method not erased");
        }
        if is_extern(self.l.u, sym) {
            return unsupported(span, "native interop");
        }
        Ok(())
    }

    /// Whether method body `rhs` is a block, possibly ascribed the value class erasure keeps it
    /// a value of (a synthetic `Typed` dotty's `ErasedValueType` stands for).
    pub fn is_block_body(&mut self, rhs: TNodeId) -> bool {
        match *self.l.tpd.tree(rhs) {
            Tree::Block { .. } => true,
            Tree::Typed { expr, tpt } => {
                let block = matches!(self.l.tpd.tree(expr), Tree::Block { .. });
                block && !self.l.tpd.span(tpt).exists() && self.l.u.value_class(self.l.tpd.tpe(rhs)).is_some()
            }
            _ => false,
        }
    }

    /// The body of method `sym`, and the attributes of what it uses: link-time conditions, methods
    /// the linker resolves.
    fn gen_method_body(
        &mut self,
        sym: SymbolId,
        paramss: Clauses,
        rhs: TNodeId,
    ) -> Result<(Body, Vec<Attr>)> {
        let clauses = self.l.tpd.clause_items(paramss).to_vec();
        let param_syms: Vec<SymbolId> = clauses
            .iter()
            .flat_map(|&c| self.l.tpd.items(c))
            .filter(|&&p| matches!(self.l.tpd.tree(p), Tree::ValDef { .. }))
            .filter_map(|&p| self.l.tpd.sym(p))
            .collect();
        let mut params = Vec::new();
        for p in param_syms {
            let info = self.l.u.info(p);
            let ty = self.value_type(info);
            let name = self.local_name(p);
            let id = self.fresh_named(&name);
            let v = self.val(Val::Local(id, ty));
            self.m.env.insert(p, v);
            params.push(Param { id, ty });
        }
        if !is_java_static(self.l.u, sym) {
            let class = self.class.expect("a method's class");
            let ty = self.this_ref(class);
            let id = self.fresh_named("this");
            self.m.this = Some(self.val(Val::Local(id, ty)));
            params.insert(0, Param { id, ty });
        }
        let entry = self.fresh();
        self.label(entry, params);
        self.bind_mutable_vars(rhs);
        let object_init = self.l.u.is_constructor(sym) && self.is_object_member(sym);
        let value = if object_init { self.val(Val::Unit) } else { self.gen_expr(rhs)? };
        self.gen_return(sym, value, self.l.tpd.span(rhs))?;
        Ok(self.finish_body())
    }

    /// Ends the current method: its body without dead blocks, and the attributes of what it uses.
    pub fn finish_body(&mut self) -> (Body, Vec<Attr>) {
        let pos = self.m.pos;
        let m = std::mem::replace(&mut self.m, Method::new(None, 0, pos));
        let buf = remove_dead_blocks(m.buf);
        let body =
            Body { insts: buf.insts, positions: buf.positions, local_names: m.local_names, scopes: m.scopes };
        let uses = [(m.uses_linktime, Attr::LinktimeResolved), (m.uses_intrinsics, Attr::UsesIntrinsic)];
        (body, uses.into_iter().filter(|(used, _)| *used).map(|(_, a)| a).collect())
    }

    /// Binds each local variable assigned in `rhs` to a slot of its own.
    pub fn bind_mutable_vars(&mut self, rhs: TNodeId) {
        for var in self.mutable_vars(rhs) {
            let info = self.l.u.info(var);
            let ty = self.value_type(info);
            let name = self.local_name(var);
            let slot = self.emit_named(Op::Var(ty), &name);
            self.m.env.insert(var, slot);
            self.m.mutable.insert(var);
        }
    }

    /// The local variables assigned in `rhs`, in the order of their first assignment (nscplugin's
    /// `CollectMethodInfo`).
    fn mutable_vars(&self, rhs: TNodeId) -> Vec<SymbolId> {
        let mut out = Vec::new();
        for t in self.l.tpd.subtrees(rhs) {
            if let Tree::Assign { lhs, .. } = *self.l.tpd.tree(t)
                && let (Tree::Ident { .. }, Some(var)) = (self.l.tpd.tree(lhs), self.l.tpd.sym(lhs))
                && !self.is_field(var)
                && !out.contains(&var)
            {
                out.push(var);
            }
        }
        out
    }

    /// `ret value`, `ret unit` for a `Unit` value.
    pub fn gen_return(&mut self, sym: SymbolId, value: ValId, span: Span) -> Result<()> {
        let sig = self.method_sig(sym, false);
        let Type::Function(_, result) = *self.pool.ty(sig) else { unreachable!("a method type") };
        let value = match *self.pool.val(value) {
            Val::Zero(_) => self.val(Val::Zero(result)),
            _ => value,
        };
        let ty = self.val_ty(value);
        if self.m.buf.labeled() && *self.pool.ty(result) != Type::Unit {
            self.check_conforms(value, result, span)?;
        }
        let value = if *self.pool.ty(ty) == Type::Unit { self.val(Val::Unit) } else { value };
        self.ret(value);
        Ok(())
    }
}
