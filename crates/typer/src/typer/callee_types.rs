// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Parameter types of function values from the method their body applies (dotty's
//! `calleeType` in `typedFunctionValue`).

use super::typed_callees::{CalleeParam, CalleeParams};
use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use names::nme;
use syntax::ast::{Ast, Attrs, NodeId, TName, Tree};
use tasty::{Kind, NameId, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Gives the types of `params` from the function `body` applies, `f(… x1, …, xN …)` with each
    /// parameter an argument once and none in `f`, and the body to type (dotty's `calleeType`):
    /// those `f`, a path to a single method, declares if they are fully defined or `f` is typed
    /// already (dotty's `TypedSplice`), else those of `f` typed ahead (`typed_callee_params`), as
    /// of the generic `g` of `g(_)`; `None` if neither has any, and for an infix `a op x`. A
    /// qualifier of `f` is typed in `ctx` and spliced. The contextual `(using x1, …, xN) => f`
    /// takes them from `contextual_callee_types`.
    pub fn callee_params(&mut self, params: &[NodeId], body: NodeId, ctx: Ctx) -> Option<CalleeParams> {
        if let Some((types, body)) = self.contextual_callee_types(params, body, ctx) {
            let types = types.into_iter().map(|tpe| CalleeParam { tpe, repeated: false }).collect();
            return Some(CalleeParams { types, body });
        }
        let mut app = body;
        while let Tree::Parens { t } = *self.ast.tree(app) {
            app = t;
        }
        let Tree::Apply { fun, .. } = *self.ast.tree(app) else { return None };
        if self.ast.attrs(app).contains(Attrs::WAS_TYPED_INFIX) {
            return None;
        }
        let positions = self.param_positions(params, app)?;

        if let Some(types) = self.declared_param_types(app, &positions, ctx) {
            return Some(CalleeParams { types, body });
        }
        match self.splices.contains_key(&fun) {
            true => None,
            false => self.typed_callee_params(app, &positions, ctx),
        }
    }

    /// Finds the position of each of `params` among the arguments of application `app`; `None` if
    /// one is no argument, several, or occurs in the function (dotty's `paramIndex`).
    fn param_positions(&self, params: &[NodeId], app: NodeId) -> Option<Vec<usize>> {
        let Tree::Apply { fun, args } = *self.ast.tree(app) else { return None };
        let args = self.ast.items(args).to_vec();
        let mut index = Vec::new();
        for &p in params {
            let Tree::ValDef { name, .. } = *self.ast.tree(p) else { return None };
            let is_param = |s: &Self, a: NodeId| {
                let a = if let Tree::Typed { expr, .. } = *s.ast.tree(a) { expr } else { a };
                matches!(*s.ast.tree(a), Tree::Ident { name: n } if n == name)
            };
            let positions: Vec<usize> = (0..args.len()).filter(|&i| is_param(self, args[i])).collect();
            let [i] = positions[..] else { return None };
            let refers = |ast: &Ast, n: NodeId| matches!(*ast.tree(n), Tree::Ident { name: m } if m == name);
            if self.ast.exists_subtree(fun, &refers) {
                return None;
            }
            index.push(i);
        }
        Some(index)
    }

    /// The types the method that `app` applies declares for its parameters at `positions`, fully
    /// defined unless the function of `app` is typed already; `None` for a `using` clause that
    /// `app` does not pass itself.
    fn declared_param_types(
        &mut self,
        app: NodeId,
        positions: &[usize],
        ctx: Ctx,
    ) -> Option<Vec<CalleeParam>> {
        let Tree::Apply { fun, .. } = *self.ast.tree(app) else { return None };
        let typed = self.splices.contains_key(&fun);
        let (method, _) = self.callee_method(fun, ctx)?;
        let method = if self.u.method(method).is_some() { method } else { self.apply_info(method)? };
        if self.u.method(method)?.contextual && !self.ast.attrs(app).contains(Attrs::USING_APPLY) {
            return None;
        }
        let types = self.param_types_at(method, positions)?;
        (typed || types.iter().all(|p| self.is_fully_defined(p.tpe))).then_some(types)
    }

    /// The info of the single method path `fun` refers to, its qualifier typed in `ctx` and
    /// spliced, its type arguments typed ahead, and the method if known; a structural method's from its refinement.
    fn callee_method(&mut self, fun: NodeId, ctx: Ctx) -> Option<(TypeId, Option<SymbolId>)> {
        if let Some(&typed) = self.splices.get(&fun) {
            let tpe = self.tpd.tpe(typed);
            return Some((self.method_info(tpe).unwrap_or(tpe), None));
        }
        if let Some(constructor) = self.proxy_callee(fun, ctx) {
            return Some(constructor);
        }
        match *self.ast.tree(fun) {
            Tree::Ident { name } if !name.is_type => {
                let text = self.text(name.name).to_owned();
                let found = self.find_ref(&text, false, ctx).ok()??;
                let [s] = found.syms[..] else { return None };
                self.complete(s);
                let info = match found.prefix {
                    Some(prefix) => self.u.member_info(prefix, s),
                    None => self.u.info(s),
                };
                Some((info, Some(s)))
            }
            Tree::Select { qualifier, name } if self.text(name.name) == nme::CONSTRUCTOR => {
                let Tree::New { tpt } = *self.ast.tree(qualifier) else { return None };
                let Tree::Ident { name } = *self.ast.tree(tpt) else { return None };
                let text = self.text(name.name).to_owned();
                let found = self.find_ref(&text, true, ctx).ok()??;
                let [c] = found.syms[..] else { return None };
                self.complete(c);
                if self.u.symbol(c).kind != Kind::Class || !self.u.type_params(c).is_empty() {
                    return None;
                }
                let [init] = self.class_members(c, nme::CONSTRUCTOR)[..] else { return None };
                self.complete(init);
                let class = match found.prefix {
                    Some(prefix) => self.ref_type(Some(prefix), c),
                    None => crate::defn::type_ref(self.u, c),
                };
                Some((self.u.member_info(class, init), Some(init)))
            }
            Tree::Select { qualifier, name } if !name.is_type && self.is_path_tree(qualifier) => {
                let text = self.text(name.name).to_owned();
                let tpe = self.callee_qualifier(fun, qualifier, name, ctx);
                let syms: Vec<_> = self
                    .type_members(tpe, &text)
                    .into_iter()
                    .filter(|&s| !self.u.is_type_symbol(s))
                    .collect();
                match syms[..] {
                    [s] => {
                        self.complete(s);
                        Some((self.u.member_info(tpe, s), Some(s)))
                    }
                    [] => {
                        let name = self.u.intern_name(&text);
                        Some((self.u.term_refinement_named(tpe, name)?, None))
                    }
                    _ => None,
                }
            }
            Tree::Apply { fun, .. } => {
                let (method, _) = self.callee_method(fun, ctx)?;
                self.u.method(method).filter(|m| !m.implicit).map(|m| (m.result, None))
            }
            Tree::TypeApply { fun, args } => {
                let (method, sym) = self.callee_method(fun, ctx)?;
                let Type::Poly { binder, params, result } = *self.u.ty(method) else {
                    return None;
                };
                let args = self.ast.items(args).to_vec();
                let names: Vec<NameId> = self.u.params_of(params).iter().map(|&(n, _)| n).collect();
                if args.len() != names.len() {
                    return None;
                }
                let mut targs = Vec::new();
                for a in args {
                    let typed = self.typed_type(a, ctx);
                    self.typed_ahead(a, typed, ctx);
                    targs.push(self.tpd.tpe(typed));
                }
                Some((self.instantiate_poly(result, binder, &names, &targs, sym), None))
            }
            _ => None,
        }
    }

    /// Gives the info of the single `apply` method of value type `tpe` (`Green.apply` of `Green(_)`).
    fn apply_info(&mut self, tpe: TypeId) -> Option<TypeId> {
        let tpe = self.u.widen(tpe);
        let mut applies = self.type_members(tpe, nme::APPLY);
        applies.retain(|&s| !self.u.is_type_symbol(s));
        let [s] = applies[..] else { return None };
        self.complete(s);
        Some(self.u.member_info(tpe, s))
    }

    /// Types `qualifier` of the called selection `fun` of member `name` in `ctx` and splices it:
    /// its type, widened.
    pub fn callee_qualifier(&mut self, fun: NodeId, qualifier: NodeId, name: TName, ctx: Ctx) -> TypeId {
        let qual = match self.splices.get(&qualifier) {
            Some(&typed) => typed,
            None => {
                let typed = self.typed(qualifier, Pt::Any, ctx.with_mode(Mode::QUALIFIER));
                let qualifier = self.spliced(typed);
                self.ast.get_mut(fun).tree = Tree::Select { qualifier, name };
                typed
            }
        };
        let tpe = self.zonk(self.tpd.tpe(qual));
        self.u.widen(tpe)
    }

    /// Whether `t` is a path of identifiers and selections, or a typed one.
    pub fn is_path_tree(&self, t: NodeId) -> bool {
        match *self.ast.tree(t) {
            Tree::Ident { .. } | Tree::This { .. } => true,
            Tree::Select { qualifier, .. } => self.is_path_tree(qualifier),
            _ => self.splices.contains_key(&t),
        }
    }
}
