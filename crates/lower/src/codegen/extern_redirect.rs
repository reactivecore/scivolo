// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenStat.scala
//! Extern methods defined in Scala: `def m(...) = externRedirect(body)` (nscplugin's
//! `ExternRedirect`, `genExternRedirect`).

use super::Gen;
use super::callee::EXTERN_REDIRECT;
use super::method::Method;
use crate::Result;
use names::nme;
use nir::{Attr, Defn, DefnKind, LexicalScope, Param, Type, Val};
use syntax::ast::constant::Constant;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

impl Gen<'_, '_> {
    /// Extern method `dd` of symbol `sym` whose body `rhs` is `externRedirect(body)`, as an always
    /// inlined function of the method's extern name and C signature: its parameters converted
    /// from C, `body` evaluated with the object as `this` (`null` in an extern trait), the result
    /// converted to C. None for another body.
    pub fn gen_extern_redirect(&mut self, dd: TNodeId, sym: SymbolId, rhs: TNodeId) -> Result<Option<Defn>> {
        let Some(body) = self.extern_redirect_body(rhs) else { return Ok(None) };
        let span = self.l.tpd.span(dd);
        let owner = self.l.u.symbol(sym).owner.expect("a method's owner");
        let name = self.extern_name(owner, sym, span)?;
        let ty = self.extern_sig(sym, span)?;
        let Type::Function(param_tys, ret) = self.pool.ty(ty).clone() else { unreachable!("a signature") };

        let pos = self.pos_or(self.l.tpd.span(rhs), self.no_pos);
        let first_scope = if self.is_block_body(rhs) { -1 } else { 0 };
        self.m = Method::new(Some(sym), first_scope, pos);
        self.m.scopes.push(LexicalScope { id: 0, parent: 0, pos });
        let params: Vec<Param> = param_tys.iter().map(|&t| self.param(t)).collect();
        let entry = self.fresh();
        self.label(entry, params.clone());
        let this = if self.l.u.is_module_class(owner) { self.gen_module(owner) } else { self.val(Val::Null) };
        self.m.this = Some(this);

        for (p, param) in self.first_params(dd).into_iter().zip(&params) {
            let info = self.l.u.info(p);
            let ty = self.value_type(info);
            let v = self.val(Val::Local(param.id, param.ty));
            let v = self.extern_result(ty, v);
            self.m.env.insert(p, v);
        }
        self.bind_mutable_vars(body);
        let value = self.gen_expr(body)?;
        let value =
            if *self.pool.ty(ret) == Type::Unit { self.val(Val::Unit) } else { self.extern_arg(ret, value) };
        self.ret(value);

        let (body, uses) = self.finish_body();
        let attrs = [Attr::AlwaysInline].into_iter().chain(uses).collect();
        Ok(Some(Defn { name, attrs, pos, kind: DefnKind::Define { ty, body } }))
    }

    /// The parameters of the first clause of method `dd`.
    fn first_params(&self, dd: TNodeId) -> Vec<SymbolId> {
        let Tree::DefDef { paramss, .. } = *self.l.tpd.tree(dd) else { unreachable!("a method") };
        let clauses = self.l.tpd.clause_items(paramss);
        let Some(&first) = clauses.first() else { return Vec::new() };
        self.l.tpd.items(first).iter().filter_map(|&p| self.l.tpd.sym(p)).collect()
    }

    /// The argument of `externRedirect(body)`, `t` or `t` under erasure's adaptations; both
    /// without those adaptations.
    fn extern_redirect_body(&self, t: TNodeId) -> Option<TNodeId> {
        if let Tree::Apply { fun, args } = *self.l.tpd.tree(t)
            && let &[body] = self.l.tpd.items(args)
            && self.callee(fun).is_some_and(|s| self.l.u.full_name(s) == EXTERN_REDIRECT)
        {
            return Some(self.strip_adaptations(body));
        }
        let stripped = self.strip_adaptations(t);
        if stripped == t { None } else { self.extern_redirect_body(stripped) }
    }

    /// `t` without boxing, casts, ascriptions and a discarded result.
    fn strip_adaptations(&self, t: TNodeId) -> TNodeId {
        match *self.l.tpd.tree(t) {
            Tree::Apply { fun, args } if self.is_boxing(fun) && self.l.tpd.items(args).len() == 1 => {
                self.strip_adaptations(self.l.tpd.items(args)[0])
            }
            Tree::TypeApply { fun, .. } if self.is_cast(fun) => match *self.l.tpd.tree(fun) {
                Tree::Select { qualifier, .. } => self.strip_adaptations(qualifier),
                _ => t,
            },
            Tree::Typed { expr, .. } => self.strip_adaptations(expr),
            Tree::Block { stats, expr }
                if self.l.tpd.items(stats).len() == 1
                    && matches!(self.l.tpd.tree(expr), Tree::Literal { value: Constant::Unit }) =>
            {
                self.strip_adaptations(self.l.tpd.items(stats)[0])
            }
            _ => t,
        }
    }

    /// The method `fun` selects, under type arguments.
    fn callee(&self, mut fun: TNodeId) -> Option<SymbolId> {
        while let Tree::TypeApply { fun: f, .. } = *self.l.tpd.tree(fun) {
            fun = f;
        }
        self.l.tpd.sym(fun)
    }

    /// Whether `fun` selects `Any.asInstanceOf`.
    fn is_cast(&self, fun: TNodeId) -> bool {
        let Some(s) = self.l.tpd.sym(fun) else { return false };
        let sym = self.l.u.symbol(s);
        sym.name == nme::AS_INSTANCE_OF && sym.owner == Some(self.l.u.defn().any)
    }

    /// Whether `fun` is `box` or `unbox` of a primitive value class's companion.
    fn is_boxing(&self, fun: TNodeId) -> bool {
        let Some(s) = self.l.tpd.sym(fun) else { return false };
        let sym = self.l.u.symbol(s);
        let owner = sym.owner.map(|o| self.l.u.binary_name(o));
        (sym.name == nme::BOX || sym.name == nme::UNBOX)
            && owner.is_some_and(|o| o.strip_suffix('$').is_some_and(super::callee::is_primitive))
    }
}
