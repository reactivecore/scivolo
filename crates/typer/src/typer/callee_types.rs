// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Parameter types of function values from the method their body applies (dotty's
//! `calleeType` and `inferredFromTarget` in `typedFunctionValue`).

use super::{Pt, Typer};
use crate::ctx::{Ctx, Mode};
use names::nme;
use syntax::ast::{Ast, NodeId, Tree};
use tasty::{Kind, NameId, SymbolId, Type, TypeId, TypeVars};

impl Typer<'_> {
    /// Whether the callee's parameter type may give a parameter of expected type `formal` its
    /// type: none, a wildcard without lower bound, one with a wildcard in it, as `Request[?]` of
    /// a default argument `identity[Request[F]](_)` of a parameter of type `Request[F] => Request[F]`,
    /// or one not fully defined.
    pub fn wants_callee_type(&mut self, formal: Option<TypeId>) -> bool {
        formal.is_none_or(|f| {
            self.is_bottom_wildcard(f) || self.has_proto_wildcard(f) || !self.is_fully_defined(f)
        })
    }

    /// The type of a parameter of expected type `formal` and callee parameter type `target`
    /// (dotty's `inferredFromTarget`): `target` fully defined, or `formal` constrained by it and fully
    /// defined; `target` fully defined if `formal` has a wildcard in it; `None` for a known
    /// `formal`, which the parameter takes.
    pub fn callee_formal(&mut self, formal: Option<TypeId>, target: TypeId) -> Option<TypeId> {
        let Some(formal) = formal.filter(|&f| !self.is_bottom_wildcard(f)) else {
            return self.fully_defined(target).ok();
        };
        let wild = self.has_proto_wildcard(formal);
        if !wild && self.is_known_formal(formal) {
            return None;
        }
        self.conforms(formal, target);
        match self.fully_defined(formal) {
            Ok(defined) if !self.has_proto_wildcard(defined) => {
                (self.u.class_symbol(defined) != Some(self.u.defn().nothing)).then_some(defined)
            }
            _ if wild => self.fully_defined(target).ok(),
            _ => None,
        }
    }

    /// Whether each open variable of `formal` has a direction, a lower bound or only contravariant
    /// occurrences (dotty's `knownFormal`, `isFullyDefined` with `ForceDegree.failBottom`).
    fn is_known_formal(&mut self, formal: TypeId) -> bool {
        let formal = self.zonk(formal);
        let variances = self.types().occurrence_variances(formal);
        self.open_vars(formal).into_iter().all(|v| {
            let (lo, _) = self.constraint.bounds(v);
            self.constraint.direction(self.u, v) != 0
                || self.constraint.has_lower_bound(v, lo)
                || variances.get(&v.0).is_some_and(|&x| x < 0)
        })
    }

    fn is_bottom_wildcard(&mut self, formal: TypeId) -> bool {
        let formal = self.zonk(formal);
        let Some((lo, _)) = self.u.bounds(formal) else { return false };
        self.u.class_symbol(lo) == Some(self.u.defn().nothing)
    }

    /// The types of `params` from the method `body` applies, `f(… x1, …, xN …)` with each
    /// parameter an argument once and `f` a path to a single method of parameter types not
    /// referring to the parameters, fully defined unless `f` is typed already (dotty's
    /// `TypedSplice`); `None` otherwise. A qualifier of `f` is typed in `ctx` and spliced.
    pub fn callee_param_types(&mut self, params: &[NodeId], body: NodeId, ctx: Ctx) -> Option<Vec<TypeId>> {
        let mut b = body;
        while let Tree::Parens { t } = *self.ast.tree(b) {
            b = t;
        }
        let Tree::Apply { fun, args } = *self.ast.tree(b) else { return None };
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
        let typed = self.splices.contains_key(&fun);
        let (method, _) = self.callee_method(fun, ctx)?;
        let method = if self.u.method(method).is_some() { method } else { self.apply_info(method)? };
        let formals = self.u.method(method)?.param_types();
        let mut types = Vec::new();
        for i in index {
            let &p = formals.get(i)?;
            let local = |s: &Self, t: TypeId| {
                s.u.any_part(t, &mut |u, part| {
                    matches!(*u.ty(part), Type::Param(..) | Type::ByName(_))
                        || u.sym_of(part).is_some_and(|s| u.symbol(s).kind == Kind::Param)
                })
            };
            let p = if let Some(elem) = self.repeated_elem(p) { self.seq_of(elem)? } else { p };
            let value = if let Type::ByName(t) = *self.u.ty(p) { t } else { p };
            if local(self, value) || !typed && !self.is_fully_defined(p) {
                return None;
            }
            types.push(p);
        }
        Some(types)
    }

    /// The info of the single method path `fun` refers to, its qualifier typed in `ctx` and
    /// spliced, its type arguments typed ahead, and the method if known; a structural method's from its refinement.
    fn callee_method(&mut self, fun: NodeId, ctx: Ctx) -> Option<(TypeId, Option<SymbolId>)> {
        if let Some(&typed) = self.splices.get(&fun) {
            let tpe = self.tpd.tpe(typed);
            return Some((self.method_info(tpe).unwrap_or(tpe), None));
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
                let qual = self.typed(qualifier, Pt::Any, ctx.with_mode(Mode::QUALIFIER));
                let qualifier = self.spliced(qual);
                self.ast.get_mut(fun).tree = Tree::Select { qualifier, name };
                let tpe = self.zonk(self.tpd.tpe(qual));
                let tpe = self.u.widen(tpe);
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

    /// Whether `t` is a path of identifiers and selections.
    fn is_path_tree(&self, t: NodeId) -> bool {
        match *self.ast.tree(t) {
            Tree::Ident { .. } | Tree::This { .. } => true,
            Tree::Select { qualifier, .. } => self.is_path_tree(qualifier),
            _ => false,
        }
    }
}
