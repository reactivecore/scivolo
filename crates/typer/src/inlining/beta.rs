// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/BetaReduce.scala
//! Applications of closures reduced to the closures' bodies, the arguments bound to the
//! parameters, the type arguments to aliases (dotty's `BetaReduce`, without anonymous classes).

use super::purity::{PURE, at_least};
use super::{Inlining, Unsupported};
use crate::tpd::TreeTypeMap;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::constant::Constant as C;
use syntax::ast::{Span, TName};
use tasty::tags::{MUTABLE, SYNTHETIC};
use tasty::{Flags, Kind, Symbol, SymbolId, Type, TypeId};

impl Inlining<'_> {
    /// `t`, owned by `owner`, beta-reduced if it applies a closure's `apply` to arguments.
    pub fn beta_reduce(&mut self, t: TNodeId, owner: SymbolId) -> Result<TNodeId, Unsupported> {
        let T::Apply { fun, args } = *self.tpd.tree(t) else { return Ok(t) };
        let (fun, targs) = match *self.tpd.tree(fun) {
            T::TypeApply { fun, args } => (fun, Some(args)),
            _ => (fun, None),
        };
        let T::Select { qualifier, name } = *self.tpd.tree(fun) else { return Ok(t) };
        let class = self.function_class(qualifier).unwrap_or_default();
        let fits = match targs {
            None => ["scala.Function", "scala.ContextFunction"]
                .iter()
                .any(|p| class.strip_prefix(p).is_some_and(|n| n.parse::<u32>().is_ok())),
            Some(_) => class == crate::defn::POLY_FUNCTION,
        };
        if self.names.text(name.name) != nme::APPLY || !fits {
            return Ok(t);
        }
        let argss: Vec<Vec<TNodeId>> =
            targs.into_iter().chain([args]).map(|l| self.tpd.items(l).to_vec()).collect();
        let mut bindings = Vec::new();
        let Some(reduced) = self.reduce(qualifier, &argss, &mut bindings, owner)? else { return Ok(t) };
        let (span, expected) = (self.tpd.span(t), self.tpd.tpe(t));
        let found = self.tpd.tpe(reduced);
        let reduced =
            if self.u.is_subtype(found, expected) { reduced } else { self.cast(reduced, expected)? };
        if bindings.is_empty() {
            self.tpd.get_mut(reduced).span = span;
            return Ok(reduced);
        }
        let stats = self.tpd.list(&bindings);
        let tpe = self.tpd.get(reduced).tpe;
        Ok(self.tpd.node(T::Block { stats, expr: reduced }, span, tpe, None))
    }

    /// The full name of the class of `t`'s type without its `apply` refinement; the type of an
    /// argument inlined from the outer scope that of its expansion.
    fn function_class(&mut self, mut t: TNodeId) -> Option<String> {
        while let T::Inlined { call: None, bindings, expansion } = *self.tpd.tree(t)
            && bindings.is_empty()
        {
            t = expansion;
        }
        let mut widened = self.u.widen(self.tpd.get(t).tpe?);
        while let Type::Refined(parent, name, _) = *self.u.ty(widened)
            && self.u.name(name) == nme::APPLY
        {
            widened = parent;
        }
        self.u.class_symbol(widened).map(|c| self.u.full_name(c))
    }

    /// The body of closure `f` applied to argument lists `argss`, through pure blocks, inlined
    /// trees, type ascriptions and casts; its argument bindings added to `bindings`.
    fn reduce(
        &mut self,
        f: TNodeId,
        args: &[Vec<TNodeId>],
        bindings: &mut Vec<TNodeId>,
        owner: SymbolId,
    ) -> Result<Option<TNodeId>, Unsupported> {
        let (span, tpe) = (self.tpd.span(f), self.tpd.get(f).tpe);
        match self.tpd.tree(f).clone() {
            T::Block { stats, expr } => {
                let stats = self.tpd.items(stats).to_vec();
                if let ([d], T::Closure { meth, .. }) = (stats.as_slice(), self.tpd.tree(expr))
                    && let T::DefDef { .. } = self.tpd.tree(*d)
                    && self.tpd.sym(*d).is_some()
                    && self.tpd.sym(*d) == self.tpd.sym(*meth)
                {
                    return self.reduce_application(*d, args, bindings, owner);
                }
                if !stats.iter().all(|&s| self.is_pure_binding(s)) {
                    return Ok(None);
                }
                let Some(e) = self.reduce(expr, args, bindings, owner)? else { return Ok(None) };
                let stats = self.tpd.list(&stats);
                Ok(Some(self.tpd.node(T::Block { stats, expr: e }, span, self.tpd.get(e).tpe.or(tpe), None)))
            }
            T::Inlined { call, bindings: defs, expansion } => {
                if !self.tpd.items(defs).to_vec().into_iter().all(|s| self.is_pure_binding(s)) {
                    return Ok(None);
                }
                let Some(e) = self.reduce(expansion, args, bindings, owner)? else { return Ok(None) };
                let tpe = self.tpd.get(e).tpe;
                Ok(Some(self.tpd.node(T::Inlined { call, bindings: defs, expansion: e }, span, tpe, None)))
            }
            T::Typed { expr, .. } => self.reduce(expr, args, bindings, owner),
            _ => match self.cast_operand(f) {
                Some(expr) => self.reduce(expr, args, bindings, owner),
                None => Ok(None),
            },
        }
    }

    pub fn is_pure_binding(&mut self, s: TNodeId) -> bool {
        match *self.tpd.tree(s) {
            T::ValDef { rhs: Some(r), .. } => {
                let mutable = self.tpd.sym(s).is_some_and(|v| self.u.symbol(v).flags.has(MUTABLE));
                !mutable && self.pure().is_pure_expr(r)
            }
            T::DefDef { .. } => true,
            _ => false,
        }
    }

    /// The body of method `def` with its parameters bound to `args` (dotty's
    /// `reduceApplication`); `None` if the argument lists do not fit the parameter clauses.
    fn reduce_application(
        &mut self,
        def: TNodeId,
        argss: &[Vec<TNodeId>],
        bindings: &mut Vec<TNodeId>,
        owner: SymbolId,
    ) -> Result<Option<TNodeId>, Unsupported> {
        let T::DefDef { paramss, rhs: Some(rhs), .. } = *self.tpd.tree(def) else { return Ok(None) };
        let clauses = self.tpd.clause_items(paramss).to_vec();
        let paramss: Vec<Vec<TNodeId>> = clauses.iter().map(|&c| self.tpd.items(c).to_vec()).collect();
        if paramss.len() != argss.len() || paramss.iter().zip(argss).any(|(p, a)| p.len() != a.len()) {
            return Ok(None);
        }
        let mut m =
            TreeTypeMap { old_owner: self.tpd.sym(def), new_owner: Some(owner), ..TreeTypeMap::default() };
        let (targs, args, params) = match (argss, &paramss[..]) {
            ([targs, args], [_, params]) => (targs.as_slice(), args, params),
            ([args], [params]) => (&[][..], args, params),
            _ => return Ok(None),
        };
        for (&p, &a) in paramss[0].iter().zip(targs) {
            let Some(ps) = self.tpd.sym(p).filter(|&s| self.u.is_type_symbol(s)) else { return Ok(None) };
            let to = self.type_arg_binding(ps, a, bindings, owner);
            m.syms.insert(ps, to);
        }
        for (&p, &a) in params.iter().zip(args) {
            let Some(ps) = self.tpd.sym(p) else { return Ok(None) };
            let mut inner = a;
            while let T::Inlined { call: None, bindings, expansion } = *self.tpd.tree(inner)
                && bindings.is_empty()
            {
                inner = expansion;
            }
            let arg_tpe = self.tpd.tpe(inner);
            let direct = match self.u.sym_ref(arg_tpe) {
                Some((None, s)) => {
                    self.u.symbol(s).kind.is_term() && self.pure().purity(a) == super::purity::PURE_PATH
                }
                _ => false,
            };
            let to = if direct {
                let Some((None, s)) = self.u.sym_ref(arg_tpe) else { return Ok(None) };
                s
            } else {
                self.arg_binding(ps, (a, arg_tpe), bindings, owner)?
            };
            if self.u.symbol(to).kind == Kind::Def {
                let result = self.u.info(to);
                m.refs.insert(ps, result);
            }
            m.syms.insert(ps, to);
        }
        let body = self.copy(&mut m, rhs, &mut |_, _, _| None)?;
        Ok(Some(self.literals_for_pure_constants(body)))
    }

    /// The type that type argument `a` of closure type parameter `p` binds: a local type `a`
    /// refers to, else a new alias of `a` whose definition is added to `bindings`.
    fn type_arg_binding(
        &mut self,
        p: SymbolId,
        a: TNodeId,
        bindings: &mut Vec<TNodeId>,
        owner: SymbolId,
    ) -> SymbolId {
        let tpe = self.tpd.tpe(a);
        let dealiased = self.u.dealias(tpe);
        if let Some((None, s)) = self.u.sym_ref(dealiased)
            && self.u.symbol(s).owner.is_some_and(|o| self.u.symbol(o).kind.is_term())
        {
            return s;
        }
        let name = self.u.symbol(p).name.clone();
        let s = self.u.define(Symbol {
            name: name.clone(),
            kind: Kind::Type,
            owner: Some(owner),
            flags: Flags::default(),
            target: None,
            is_extern: false,
            name_kind: self.u.symbol(p).name_kind,
            decls: Vec::new(),
            tree: None,
        });
        let alias = self.u.intern_type(Type::Alias(tpe));
        self.u.set_info(s, alias);
        let span = self.tpd.span(a);
        let rhs = self.tpd.node(T::TypeTree { inferred: false }, Span::at(span.start()), Some(alias), None);
        let name = TName { name: self.names.intern(&name), is_type: true };
        bindings.push(self.tpd.node(T::TypeDef { name, rhs }, span, None, Some(s)));
        s
    }

    /// The symbol of a new binding of argument `a` of type `arg_tpe` of closure parameter `p`,
    /// its definition added to `bindings` unless the argument is a pure constant or unit.
    fn arg_binding(
        &mut self,
        p: SymbolId,
        (a, arg_tpe): (TNodeId, TypeId),
        bindings: &mut Vec<TNodeId>,
        owner: SymbolId,
    ) -> Result<SymbolId, Unsupported> {
        let p_info = self.u.info(p);
        let by_name = self.u.by_name(p_info).is_some();
        let builtins = self.u.defn();
        let widened = self.u.widen(arg_tpe);
        let bottom =
            self.u.class_symbol(widened).is_some_and(|c| c == builtins.nothing || c == builtins.null);
        let constant = matches!(self.u.ty(arg_tpe), Type::Constant(..) | Type::Str(_));
        let tpe = if bottom {
            let p_info = self.u.by_name(p_info).unwrap_or(p_info);
            self.u.widen(p_info)
        } else if constant {
            arg_tpe
        } else {
            widened
        };
        let name = self.u.symbol(p).name.clone();
        let s = self.u.define(Symbol {
            name: name.clone(),
            kind: if by_name { Kind::Def } else { Kind::Val },
            owner: Some(owner),
            flags: Flags::default().with(SYNTHETIC),
            target: None,
            is_extern: false,
            name_kind: self.u.symbol(p).name_kind,
            decls: Vec::new(),
            tree: None,
        });
        self.u.set_info(s, tpe);
        let unit = self.u.is_class_named(tpe, crate::defn::UNIT);
        if by_name || !((constant || unit) && at_least(self.pure().purity(a), PURE)) {
            let span = self.tpd.span(a);
            let tpt = self.tpd.node(T::TypeTree { inferred: false }, Span::at(span.start()), Some(tpe), None);
            let name = TName { name: self.names.intern(&name), is_type: false };
            let tree = match by_name {
                true => T::DefDef { name, paramss: self.tpd.clauses(&[]), tpt, rhs: Some(a) },
                false => T::ValDef { name, tpt, rhs: Some(a) },
            };
            bindings.push(self.tpd.node(tree, span, None, Some(s)));
        }
        Ok(s)
    }

    /// `t` with each pure subtree of a constant or unit type replaced by its literal.
    fn literals_for_pure_constants(&mut self, t: TNodeId) -> TNodeId {
        let type_ref = self.tpd.sym(t).is_some_and(|s| self.u.is_type_symbol(s));
        let is_term =
            !type_ref && !matches!(self.tpd.tree(t), T::TypeTree { .. } | T::AppliedTypeTree { .. });
        if is_term && let Some(tpe) = self.tpd.get(t).tpe {
            let value = self.constant_of_type(tpe).or_else(|| {
                let unit = self.u.is_class_named(tpe, crate::defn::UNIT);
                unit.then_some(C::Unit)
            });
            if let Some(value) = value
                && !matches!(self.tpd.tree(t), T::Literal { .. })
                && self.pure().is_pure_expr(t)
            {
                let tpe = crate::tpd::constant_type_of(self.u, &value);
                return self.tpd.node(T::Literal { value }, self.tpd.span(t), Some(tpe), None);
            }
        }
        let expr = self.result_expr(t);
        crate::tpd::map_traversed(self, t, &mut |i, c| i.literals_for_pure_constants(c));
        if let Some(e) = self.result_expr(t).filter(|&e| Some(e) != expr) {
            self.tpd.get_mut(t).tpe = self.tpd.get(e).tpe;
        }
        t
    }

    /// The expression giving the value of block or inlined tree `t`.
    fn result_expr(&self, t: TNodeId) -> Option<TNodeId> {
        match *self.tpd.tree(t) {
            T::Block { expr, .. } | T::Inlined { expansion: expr, .. } => Some(expr),
            _ => None,
        }
    }
}
