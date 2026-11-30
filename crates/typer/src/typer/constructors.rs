// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! `new C` (dotty's `typedNew`) and the types of constructors and their calls.

use super::Typer;
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::NodeId;
use tasty::tags::{ABSTRACT, TRAIT};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Reports the wildcard arguments of the class type `tpt` of a `new` or parent.
    fn check_no_wildcard_args(&mut self, tpt: TNodeId) {
        let T::AppliedTypeTree { args, .. } = *self.tpd.tree(tpt) else { return };
        for arg in self.tpd.items(args).to_vec() {
            if matches!(self.tpd.tree(arg), T::TypeBoundsTree { .. }) {
                self.error_at(self.tpd.span(arg), "Type argument must be fully defined");
            }
        }
    }

    pub fn typed_new(&mut self, id: NodeId, tpt_id: NodeId, ctx: Ctx) -> TNodeId {
        let tpt = self.typed_type(tpt_id, ctx);
        let tpe = self.tpd.tpe(tpt);
        if self.u.lambda(tpe).is_some() {
            return self.new_of_type_lambda(id, tpt_id, tpe);
        }
        if let T::Select { qualifier, .. } = *self.tpd.tree(tpt)
            && !matches!(self.tpd.tree(qualifier), T::SingletonTypeTree { .. })
            && !self.is_stable_path(qualifier)
        {
            return self.unsupported(id, "new with an unstable prefix");
        }
        self.check_no_wildcard_args(tpt);
        if let Some(s) = self.u.sym_of(tpe)
            && self.u.symbol(s).kind == Kind::Type
        {
            self.complete(s);
        }
        if self.is_abstract_new_type(tpe) {
            self.check_new_of_abstract_type(id, tpe, ctx);
        }
        if let Some(c) = self.u.class_symbol(tpe)
            && !self.is_abstract_type(tpe)
            && !self.unchecked_news.contains(&id)
        {
            let flags = self.u.symbol(c).flags;
            if let Some(&annot) = self.annotation_news.get(&id)
                && self.u.classfile_retention(c).is_some()
            {
                self.uncheck_java_annotation_news(annot);
            }
            if (flags.has(TRAIT) || flags.has(ABSTRACT)) && !self.java_annotation_news.contains(&id) {
                let name = self.u.symbol(c).name.clone();
                let span = self.tpd.span(tpt);
                self.post_typer_error(span, super::errors::cannot_instantiate(&name, flags.has(TRAIT)));
            }
            self.ensure_self(c);
            if let Some(given) = self.u.given_self_type(c) {
                let seen = self.u.as_seen_from(given, tpe, c);
                if !self.conforms(tpe, seen) {
                    return self.unsupported(id, "new of a class not conforming to its self type");
                }
            }
        }
        if let Some(c) = self.u.sym_of(tpe).filter(|&c| self.u.is_class(c))
            && !self.u.type_params(c).is_empty()
        {
            match self.eta_expanded(c, tpe) {
                Ok(lambda) => {
                    let lambda = match self.is_java_class_name(c) {
                        true => self.java_eta_expanded(c, lambda).unwrap_or(lambda),
                        false => lambda,
                    };
                    let node = self.tpd.get_mut(tpt);
                    (node.tpe, node.sym) = (Some(lambda), None);
                }
                Err(what) => return self.unsupported(id, what),
            }
        }
        let span = self.ast.span(id);
        let tpe = self.eta_expansion_tycon(tpe).unwrap_or(tpe);
        self.tpd.node(T::New { tpt }, span, Some(tpe), None)
    }

    /// `C` if `t` dealiases to `[Ps] =>> C[Ps]` (dotty's `typeOfNew`).
    fn eta_expansion_tycon(&mut self, t: TypeId) -> Option<TypeId> {
        let dealiased = self.u.dealias(t);
        let lambda = self.u.lambda(dealiased)?;
        let n = lambda.params.len();
        let (tycon, args) = self.u.applied(lambda.result)?;
        let own = args.len() == n
            && args.iter().enumerate().all(|(i, &a)| self.u.param_ref(a) == Some((lambda.binder, i as u32)));
        own.then_some(tycon)
    }

    /// `[Ps] =>> C[Ps]` for the type parameters `Ps` of class `c`, referenced by `class`.
    pub fn eta_expanded(&mut self, c: SymbolId, class: TypeId) -> Result<TypeId, &'static str> {
        let tparams = self.u.type_params(c);
        let prefix = self.u.sym_ref(class).and_then(|(p, _)| p).filter(|&p| self.u.package_of(p).is_none());
        let binder = self.u.fresh_binder();
        let mut params = Vec::new();
        for &p in &tparams {
            self.complete(p);
            let owner = self.u.symbol(c).owner.filter(|&o| self.u.symbol(o).kind == Kind::Class);
            let info = match prefix {
                Some(prefix) => {
                    let info = self.u.member_info(prefix, p);
                    owner.map_or(info, |o| self.u.as_seen_from(info, prefix, o))
                }
                None => self.u.info(p),
            };
            let info = self.u.map_type(info, &mut |u, part| {
                let (q, s) = u.sym_ref(part)?;
                let i = tparams.iter().position(|&p| p == s)?;
                let own = match q.map(|q| u.this_of(q)) {
                    None => true,
                    Some(Some(t)) => u.class_symbol(t) == Some(c),
                    Some(None) => false,
                };
                own.then(|| u.intern_type(Type::Param(binder, i as u32)))
            });
            let mut dependent = false;
            self.u.map_type(info, &mut |u, part| {
                dependent |= match *u.ty(part) {
                    Type::Sym(_, s) => tparams.contains(&s),
                    Type::This(t) => prefix.is_some() && u.class_symbol(t) == Some(c),
                    _ => false,
                };
                None
            });
            if dependent {
                return Err("type parameter bounds referring to type parameters");
            }
            params.push((self.u.interned_name(p), info));
        }
        let args: Vec<_> =
            (0..params.len()).map(|i| self.u.intern_type(Type::Param(binder, i as u32))).collect();
        let result = self.u.intern_applied(class, &args);
        Ok(self.u.intern_lambda(binder, &params, result))
    }

    /// `info` of `s` if `s` is a constructor selected from `prefix`, its `Unit` result replaced by
    /// its class, as `prefix` refers to it unless the class is static or `prefix` a package path,
    /// applied to its type parameters (dotty's `effectiveResultType`).
    pub fn effective_constructor_info(
        &mut self,
        s: SymbolId,
        info: TypeId,
        prefix: Option<TypeId>,
    ) -> TypeId {
        let sym = self.u.symbol(s);
        let Some(owner) = sym.owner.filter(|_| sym.name == nme::CONSTRUCTOR && sym.kind == Kind::Def) else {
            return info;
        };
        let tycon = prefix.map(|p| self.u.applied(p).map_or(p, |(tc, _)| tc));
        let package = |u: &tasty::Universe, p: Option<TypeId>| {
            p.is_some_and(|p| matches!(u.ty(p), Type::PackageName(_)) || u.package_of(p).is_some())
        };
        let fixed = self.u.is_static_symbol(owner) && !self.u.sees_opaques(owner);
        let class = match tycon {
            Some(tc)
                if !fixed && self.u.sym_ref(tc).is_some_and(|(p, c)| c == owner && !package(self.u, p)) =>
            {
                tc
            }
            _ => crate::defn::type_ref(self.u, owner),
        };
        match *self.u.ty(info) {
            Type::Poly { binder, params, result } => {
                let arity = self.u.params_of(params).len();
                let args: Vec<_> =
                    (0..arity).map(|i| self.u.intern_type(Type::Param(binder, i as u32))).collect();
                let class = self.u.intern_applied(class, &args);
                let result = self.with_final_result(owner, result, class, &mut Vec::new());
                self.u.intern_type(Type::Poly { binder, params, result })
            }
            _ => self.with_final_result(owner, info, class, &mut Vec::new()),
        }
    }

    /// The type of a call of constructor `ctor` on `new` of type `class`, whose method type gives
    /// `result`: `result` if it names the constructor's class, else the class itself unless
    /// `class` applies it to arguments.
    pub fn constructor_result(&mut self, ctor: SymbolId, class: TypeId, result: TypeId) -> TypeId {
        let owner = self.u.symbol(ctor).owner;
        let names_owner = |u: &tasty::Universe, t| {
            u.sym_of(u.applied(t).map_or(t, |(c, _)| c)).is_some_and(|c| Some(c) == owner)
        };
        match owner {
            _ if names_owner(self.u, self.without_refinements(result)) => result,
            Some(o) if self.u.applied(class).is_none() => crate::defn::type_ref(self.u, o),
            _ => class,
        }
    }

    /// The primary constructor of the companion class of object class `module`.
    pub fn companion_constructor(&mut self, module: SymbolId) -> Option<SymbolId> {
        let name = tasty::module_name(&self.u.symbol(module).name)?.to_owned();
        let owner = self.u.symbol(module).owner?;
        let decls = self.u.symbol(owner).decls.clone();
        let named = |t: &Self| {
            decls.into_iter().find(|&d| t.u.symbol(d).kind == Kind::Class && t.u.symbol(d).name == name)
        };
        let companion = self.u.block_companion(module).or_else(|| named(self))?;
        self.complete(companion);
        self.syms.primary_ctors.get(&companion).copied()
    }
}
