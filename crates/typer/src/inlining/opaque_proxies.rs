// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//! The proxy of the `this` of an object or class with opaque types around an inline method,
//! bound through a proxy whose refined type exposes the aliases (dotty's `canElideThis`,
//! `accountForOpaques`, `addOpaqueProxies`, `OpaqueProxy`).

use super::expand::Expansion;
use super::{Inlining, Unsupported};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{Span, TName};
use tasty::tags::{INLINEPROXY, OPAQUE};
use tasty::{Flags, Kind, Symbol, SymbolId, Type, TypeId};

impl Expansion<'_, '_> {
    /// The object with opaque types enclosing method `meth` whose `this` body `body` refers to,
    /// with the proxy of that `this`, its bindings put after the `$proxyN` of the arguments:
    /// `$proxyN`, the object cast to its type refined by the aliases, and `C$_this`, that proxy,
    /// for a call outside it also those of the static objects between it and `meth`, after the
    /// proxies `this` of the classes in it; for a class whose `this` is among the proxies `this`,
    /// that proxy bound to a `$proxyN`; for a call of an object's method through the `C$_this` of
    /// an enclosing expansion, a `$proxyN` of that `C$_this`, or of the object with opaque types it
    /// is selected from, with the proxies of the objects between.
    pub fn bind_opaque_this(
        &mut self,
        (fun, meth): (TNodeId, SymbolId),
        body: TNodeId,
        this: &[(SymbolId, SymbolId)],
    ) -> Result<Vec<(SymbolId, SymbolId)>, Unsupported> {
        let mut owner = self.i.u.symbol(meth).owner;
        let module = loop {
            let Some(o) = owner else { return self.bind_tasty_objects(meth, body, this) };
            if self.i.u.has_opaques(o) {
                break o;
            }
            owner = self.i.u.symbol(o).owner;
        };
        let (mut uses, mut outers) = (false, Vec::new());
        self.i.this_refs(body, module, &mut uses, &mut outers);
        if !uses {
            return Ok(Vec::new());
        }
        let refused = self.err("inline method of an object with opaque types");
        let class_proxy = this.iter().find(|&&(c, _)| c == module);
        let cls = self.i.u.symbol(meth).owner.ok_or(refused)?;
        let of_object = self.i.u.is_static_owner(cls) || cls == module;
        let enclosing = self.enclosing_this_proxy(fun).filter(|_| of_object);
        let inside =
            std::iter::successors(Some(self.owner), |&o| self.i.u.symbol(o).owner).any(|o| o == module);
        if self.i.u.sees_opaques(module) && (inside || class_proxy.is_some() || enclosing.is_some()) {
            return Err(refused);
        }
        if let Some(&(_, proxy)) = class_proxy {
            return self.open_class_this(Some(meth), proxy).map(|()| Vec::new());
        }
        if let Some(outer) = enclosing {
            return self.bind_enclosed_objects((module, meth), body, outer);
        }
        if inside && self.prefix_is_this_of(fun, meth, module) {
            return Ok(Vec::new());
        }
        if !self.i.u.is_static_owner(module) {
            return Err(refused);
        }
        self.open_prefix_opaques(this)?;
        if inside {
            return self.bind_inner_opaque_this((module, meth), body, this.len());
        }
        self.bind_seen_static_objects(cls, body, this.len())
    }

    /// Opens the paths of the proxies `this` (`open_prefix_opaques`) and binds, after them, those of
    /// the static objects with opaque types read from TASTy around the class of method `meth`, as
    /// `refined$_this` for `c.one` of `object refined { opaque type Pos = Int; class C { … } }`.
    fn bind_tasty_objects(
        &mut self,
        meth: SymbolId,
        body: TNodeId,
        this: &[(SymbolId, SymbolId)],
    ) -> Result<Vec<(SymbolId, SymbolId)>, Unsupported> {
        self.open_prefix_opaques(this)?;
        match self.i.u.symbol(meth).owner.filter(|&c| !self.i.u.is_static_owner(c)) {
            Some(cls) => self.bind_seen_static_objects(cls, body, this.len()),
            None => Ok(Vec::new()),
        }
    }

    /// The type of the `C$_this` of an enclosing expansion that call reference `fun` goes through.
    fn enclosing_this_proxy(&mut self, fun: TNodeId) -> Option<TypeId> {
        let q = self.call_prefix(fun)?;
        let qt = self.i.tpd.tpe(q);
        let s = self.i.u.sym_of(qt)?;
        self.i.u.symbol(s).flags.has(INLINEPROXY).then_some(qt)
    }

    /// The proxy of the `this` of `module` for a call through `outer`, an enclosing `C$_this`:
    /// `C$_this`, bound to a `$proxyN` of `outer` that exposes the aliases.
    pub fn bind_nested_opaque_this(
        &mut self,
        module: SymbolId,
        meth: SymbolId,
        outer: TypeId,
    ) -> Result<(SymbolId, SymbolId), Unsupported> {
        let point = Span::at(self.i.tpd.span(self.call).point());
        let opaque = self
            .opaque_proxy(outer, Some(meth), point)
            .ok_or(self.err("inline method of an object with opaque types"))?;
        let opaque_ref = self.i.u.intern_type(Type::Sym(None, opaque));
        let proxy = self.this_proxy_symbol(module, opaque_ref);
        let outer_sym = self.i.u.sym_of(outer).expect("a reference to a proxy");
        let outer_name = self.i.u.symbol(outer_sym).name.clone();
        let name = TName { name: self.i.names.intern(&outer_name), is_type: false };
        let rhs = self.i.tpd.node(T::Ident { name }, point, Some(opaque_ref), Some(opaque));
        self.bind_proxy(proxy, rhs, point, self.opaque_refs.len());
        Ok((module, proxy))
    }

    /// Rebinds each proxy of `this` bound to a path to an object with opaque types to the
    /// `$proxyN` of that path, and binds a `$proxyN` of each prefix of the path to an object with
    /// opaque types (dotty's `accountForOpaques` of a `this` proxy).
    fn open_prefix_opaques(&mut self, this: &[(SymbolId, SymbolId)]) -> Result<(), Unsupported> {
        for &(_, proxy) in this {
            let path = self.i.u.info(proxy);
            let Some(s) = self.i.u.sym_of(path) else { continue };
            let opened = self.opaque_refs.iter().any(|&(_, p)| p == s);
            if self.i.u.symbol(s).kind.is_term() && !opened && self.opaque_base(path, None).is_some() {
                self.open_class_this(None, proxy)?;
            }
            self.open_path_prefixes(path);
        }
        Ok(())
    }

    /// Rebinds `proxy`, the proxy of the `this` of a class with opaque types bound to a path, to
    /// the `$proxyN` of that path, one enclosing `meth` if given; one bound to a `this` stays
    /// (dotty's `accountForOpaques`).
    fn open_class_this(&mut self, meth: Option<SymbolId>, proxy: SymbolId) -> Result<(), Unsupported> {
        let refused = self.err("inline method of a class with opaque types through a prefix that is no path");
        let path = self.i.u.info(proxy);
        if self.i.u.this_of(path).is_some() {
            return Ok(());
        }
        if !self.i.u.sym_of(path).is_some_and(|s| self.i.u.symbol(s).kind.is_term()) {
            return Err(refused);
        }
        let point = Span::at(self.i.tpd.span(self.call).point());
        let opaque = self.opaque_proxy(path, meth, point).ok_or(refused)?;
        let at = self.bindings.iter().position(|&b| self.i.tpd.sym(b) == Some(proxy)).ok_or(refused)?;
        let T::ValDef { tpt, rhs: Some(rhs), .. } = *self.i.tpd.tree(self.bindings[at]) else {
            return Err(refused);
        };
        let (T::Ident { name } | T::Select { name, .. }) = *self.i.tpd.tree(rhs) else { return Err(refused) };
        let opaque_ref = self.i.u.intern_type(Type::Sym(None, opaque));
        self.i.u.set_info(proxy, opaque_ref);
        let (rhs_span, tpt_span) = (self.i.tpd.span(rhs), self.i.tpd.span(tpt));
        let rhs = self.i.tpd.node(T::Ident { name }, rhs_span, Some(opaque_ref), Some(opaque));
        self.bindings.remove(at);
        let defined = self.bindings.iter().position(|&b| self.i.tpd.sym(b) == Some(opaque)).ok_or(refused)?;
        self.bind_proxy(proxy, rhs, tpt_span, at.max(defined + 1));
        Ok(())
    }

    pub fn local(&mut self, name: String, flags: Flags, info: TypeId) -> SymbolId {
        let name_kind = self.i.names.name_kind(&name);
        let s = self.i.u.define(Symbol {
            name,
            kind: Kind::Val,
            owner: Some(self.owner),
            flags,
            target: None,
            is_extern: false,
            name_kind,
            decls: Vec::new(),
            tree: None,
        });
        self.i.u.set_info(s, info);
        s
    }
}

impl Inlining<'_> {
    /// `module_ref` refined by the aliases of the opaque types of its class `module`, the last
    /// declared innermost (dotty's `OpaqueProxy.apply`).
    pub fn opaques_exposed(&mut self, module_ref: TypeId, module: SymbolId) -> TypeId {
        let decls = self.u.symbol(module).decls.clone();
        let mut refined = module_ref;
        for d in decls.into_iter().rev() {
            let s = self.u.symbol(d);
            if s.kind != Kind::Type || !s.flags.has(OPAQUE) {
                continue;
            }
            let name = self.u.interned_name(d);
            let Some(alias) = self.u.opaque_rhs(d) else { continue };
            if let Some(binder) = self.u.lambda(alias).map(|l| l.binder) {
                let variances = self.u.variances(d);
                self.u.declare_lambda_variances(binder, variances);
            }
            let seen = self.u.as_seen_from(alias, module_ref, module);
            let info = self.u.intern_type(Type::Alias(seen));
            refined = self.u.intern_type(Type::Refined(refined, name, info));
        }
        refined
    }
}
