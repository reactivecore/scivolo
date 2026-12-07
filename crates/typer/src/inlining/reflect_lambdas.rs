// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//! `Lambda.apply` and `Closure.apply` of `quotes.reflect`: the closure of a method a macro
//! defined.

use super::Reflect;
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::Refusal;
use syntax::ast::Span;
use tasty::{Binding, SymbolId, Type, TypeId};

impl Reflect<'_> {
    /// `unpositioned_closure(def)` positioned as by `with_default_pos` (dotty's `Lambda.apply`).
    pub fn closure(&mut self, def: TNodeId) -> Result<TNodeId, Refusal> {
        let block = self.unpositioned_closure(def)?;
        Ok(self.with_default_pos(block))
    }

    /// `{ def; closure(def) }` of method definition `def` with one clause of parameters, of the
    /// function type of the method's, without spans but `def`'s (dotty's
    /// `tpd.Closure(meth, rhsFn)`).
    pub fn unpositioned_closure(&mut self, def: TNodeId) -> Result<TNodeId, Refusal> {
        let meth = self.tpd.sym(def).filter(|_| matches!(self.tpd.tree(def), T::DefDef { .. }));
        let meth = meth.ok_or(Refusal::gap("Lambda.apply of another tree than a method definition"))?;
        let closure = self.closure_at(meth, Span::NONE)?;
        let stats = self.tpd.list(&[def]);
        Ok(self.build()?.block(stats, closure, Span::NONE))
    }

    /// The closure of method `meth` with one clause of parameters, of the function type of the
    /// method's (dotty's `tpd.Closure(Nil, meth, EmptyTree)`).
    pub fn closure_of(&mut self, meth: SymbolId) -> Result<TNodeId, Refusal> {
        self.closure_at(meth, self.span)
    }

    fn closure_at(&mut self, meth: SymbolId, span: Span) -> Result<TNodeId, Refusal> {
        let info = self.u.info(meth);
        let Some(Binding { params, result, implicit: false, .. }) = self.u.method(info) else {
            return Err(Refusal::gap("Lambda.apply of another type than a method type"));
        };
        if matches!(self.u.ty(result), Type::Method { .. } | Type::Poly { .. }) {
            return Err(Refusal::gap("Lambda.apply of a curried method type"));
        }
        let mut types: Vec<TypeId> = params.iter().map(|&(_, t)| t).collect();
        let class = self.u.class_ref(&format!("scala.Function{}", types.len()));
        types.push(result);
        let fun_tpe = self.u.intern_applied(class, &types);
        let meth_tpe = self.u.intern_type(Type::Sym(None, meth));
        let ident = self.build()?.ident(meth, meth_tpe, span);
        let env = self.tpd.list(&[]);
        Ok(self.tpd.node(T::Closure { env, meth: ident, tpt: None }, span, Some(fun_tpe), None))
    }
}
