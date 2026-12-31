// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//! The proxy of the `this` of an inline method's class: bound to the call's prefix unless the
//! call is inside the class, and the trees standing for `this` in the expansion (dotty's
//! `registerType` for `this`, `computeThisBindings`, `canElideThis`).

use super::expand::Expansion;
use super::{Inlining, Unsupported};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::Span;
use tasty::{Kind, SymbolId, Type, TypeId};

impl Expansion<'_, '_> {
    /// The tree of the prefix of call reference `fun`, if it has one: the package object for a
    /// member it inherits, selected through its package (dotty's `makePackageObjPrefixExplicit`).
    pub fn call_prefix(&mut self, fun: TNodeId) -> Option<TNodeId> {
        if let Some(object) = self.inheriting_package_object(fun) {
            return Some(object);
        }
        match *self.i.tpd.tree(fun) {
            T::Select { qualifier, .. } => Some(qualifier),
            _ => self.ident_prefix(fun),
        }
    }

    /// A reference to the package object that call reference `fun`, a member it inherits
    /// selected through its package, is a member of.
    fn inheriting_package_object(&mut self, fun: TNodeId) -> Option<TNodeId> {
        let (p, s) = self.i.u.sym_ref(self.i.tpd.get(fun).tpe?)?;
        let object = crate::defn::selected_package_object(self.i.u, p?, s)?;
        if self.i.u.symbol(s).owner == Some(object) {
            return None;
        }
        let module = self.i.u.source_module(object)?;
        let tpe = crate::defn::type_ref(self.i.u, module);
        self.i.singleton(tpe, Span::at(self.i.tpd.span(fun).start()))
    }

    /// The classes and proxies of the `this`es the call needs, innermost first, their bindings
    /// put after the `$proxyN` of the arguments: none if local, a static object's without opaque
    /// types or called inside its class, nor for its class if the body does not refer to its `this`
    /// and the prefix is idempotent.
    pub fn bind_this(
        &mut self,
        fun: TNodeId,
        meth: SymbolId,
        body: TNodeId,
    ) -> Result<Vec<(SymbolId, SymbolId)>, Unsupported> {
        let cls = self.i.u.symbol(meth).owner.ok_or(self.err("inline method"))?;
        let prefix = self.call_prefix(fun).or_else(|| self.inheriting_this(fun, cls));
        let impure = prefix.is_some_and(|q| !self.i.pure().is_idempotent_expr(q));
        if self.i.u.is_static_owner(cls) {
            return self.bind_static_opaque_this((cls, meth), body, (prefix, impure));
        }
        if self.i.u.symbol(cls).kind.is_term() {
            return Ok(Vec::new());
        }
        if self.i.u.symbol(cls).kind != Kind::Class {
            return Err(self.err("inline method of a type"));
        }
        let mut uses = false;
        let mut outers = Vec::new();
        self.i.this_refs(body, cls, &mut uses, &mut outers);
        outers.retain(|&c| !crate::sealed::is_contained_in(self.i.u, c, meth));
        let Some(q) = prefix else {
            if outers.is_empty() {
                return Ok(Vec::new());
            }
            let q = self.prefix_this(fun, cls)?;
            let qt = self.i.tpd.tpe(q);
            return self.bind_outer_this((cls, q, qt), &outers, None, true);
        };
        if let T::Super { qual, .. } = *self.i.tpd.tree(q) {
            return match (uses, outers.is_empty()) {
                (false, true) => Ok(Vec::new()),
                (true, _) => Err(self.err("inline call through super")),
                (false, false) => {
                    let qt = self.i.tpd.tpe(qual);
                    self.bind_outer_this((cls, qual, qt), &outers, None, true)
                }
            };
        }
        let qt = self.i.tpd.tpe(q);
        let mut proxies = Vec::new();
        let elided = self.i.u.this_of(qt).is_some_and(|c| self.i.u.class_symbol(c) == Some(cls));
        if !elided && (uses || impure) {
            proxies.push((cls, self.bind_class_this(cls, q, qt)?));
        }
        let pure = !proxies.is_empty() || self.i.pure().is_pure_expr(q);
        let last = proxies.first().map(|&(_, p)| p);
        proxies.extend(self.bind_outer_this((cls, q, qt), &outers, last, pure)?);
        Ok(proxies)
    }

    /// The proxy of the `this` of class `cls` for call prefix `q` of type `qt`, bound after
    /// the `$proxyN` of the arguments.
    fn bind_class_this(&mut self, cls: SymbolId, q: TNodeId, qt: TypeId) -> Result<SymbolId, Unsupported> {
        let stable = match *self.i.u.ty(qt) {
            Type::Sym(..) => crate::typer::stability::is_stable_path(self.i.u, qt),
            Type::This(_) => true,
            _ => false,
        };
        let info = if stable { qt } else { self.i.u.widen(qt) };
        let proxy = self.this_proxy_symbol(cls, info);
        let call_span = self.i.tpd.span(self.call);
        let point = Span::at(call_span.point());
        let widened = self.i.u.widen(info);
        let widened_cls = self.i.u.class_symbol(widened);
        let module = widened_cls.filter(|&c| self.i.u.is_static_module(c));
        let module = module.and_then(|c| self.i.u.source_module(c));
        let term_ref = self.i.u.sym_ref(qt).is_some();
        let pure_ref = if stable && term_ref && self.i.pure().is_pure_expr(q) {
            self.i.singleton(qt, point)
        } else if let Some(m) = module {
            let tpe = crate::defn::type_ref(self.i.u, m);
            self.i.singleton(tpe, point)
        } else {
            None
        };
        let (rhs, tpt_span) = match pure_ref {
            Some(r) => (r, point),
            None => {
                let mut m = crate::tpd::TreeTypeMap {
                    old_owner: Some(self.owner),
                    new_owner: Some(proxy),
                    ..Default::default()
                };
                let rhs = self.i.copy(&mut m, q, &mut |_, _, _| None)?;
                (rhs, Span::at(self.i.tpd.span(rhs).start()))
            }
        };
        self.bind_proxy(proxy, rhs, tpt_span, self.opaque_refs.len());
        Ok(proxy)
    }
}

impl Inlining<'_> {
    /// Identifier `t` as a selection from the `this` of its prefix if the prefix cannot be elided
    /// where the expansion is (dotty's `needsSelect` in `InlineTyper.typedIdent`).
    pub fn ident_as_select(&mut self, t: TNodeId) -> Result<TNodeId, Unsupported> {
        let (&T::Ident { name }, Some(tpe)) = (self.tpd.tree(t), self.tpd.get(t).tpe) else { return Ok(t) };
        let Some((Some(p), s)) = self.u.sym_ref(tpe) else { return Ok(t) };
        if name.is_type || !self.u.symbol(s).kind.is_term() || self.is_elidable_prefix(p, s) {
            return Ok(t);
        }
        let span = self.tpd.span(t);
        let this =
            self.this_tree(p, span).ok_or((span, "inline body identifier of a prefix other than this"))?;
        Ok(self.tpd.node(T::Select { qualifier: this, name }, span, Some(tpe), Some(s)))
    }

    /// Notes in `uses` whether the leaves of `t` refer to the `this` of class `cls`, and adds to
    /// `outer` the other classes that are no static owners whose `this` they refer to.
    pub fn this_refs(&mut self, t: TNodeId, cls: SymbolId, uses: &mut bool, outer: &mut Vec<SymbolId>) {
        let leaf = matches!(self.tpd.tree(t), T::This { .. } | T::Ident { .. } | T::TypeTree { .. });
        if leaf && let Some(tpe) = self.tpd.get(t).tpe {
            let mut classes = Vec::new();
            self.u.any_part_mut(tpe, &mut |u, part| {
                if let Some(c) = u.this_of(part) {
                    classes.extend(u.class_symbol(c));
                }
                false
            });
            for c in classes {
                if c == cls {
                    *uses = true;
                } else if !self.u.is_static_owner(c) && !outer.contains(&c) {
                    outer.push(c);
                }
            }
        }
        for c in self.tpd.traversed(t) {
            self.this_refs(c, cls, uses, outer);
        }
    }
}

/// The tree replacing `t` in the copied body if it refers to the `this` of class `cls` proxied by
/// `proxy`: the proxy as an argument inlined from outside for `this` and, after the typer, for a
/// self name (dotty's `PostTyper` makes it a `this`), the proxy for a self name in the typer, a
/// selection from the proxy for an identifier of a member unless `m` keeps it as a static
/// reference.
pub fn replace_this(
    i: &mut Inlining<'_>,
    m: &crate::tpd::TreeTypeMap,
    (cls, proxy): (SymbolId, SymbolId),
    call: Span,
    t: TNodeId,
) -> Option<TNodeId> {
    let tpe = i.tpd.get(t).tpe?;
    let kept = m.stop_at_static && super::prefix_seen::is_static_ref(i.u, tpe);
    let proxy_tpe = i.u.intern_type(Type::Sym(None, proxy));
    let is_cls = |i: &mut Inlining<'_>, c| i.u.class_symbol(c) == Some(cls);
    let prefix_this = i.u.sym_ref(tpe).and_then(|(p, _)| p).and_then(|p| i.u.this_of(p));
    let prefix_is_cls = prefix_this.is_some_and(|c| is_cls(i, c));
    let this_tree = match *i.tpd.tree(t) {
        T::This { .. } => true,
        T::Ident { name } => !name.is_type && !i.transparent_only,
        _ => false,
    };
    match (i.tpd.tree(t).clone(), *i.u.ty(tpe)) {
        (_, Type::This(c)) if this_tree && is_cls(i, c) => {
            let inner = i.singleton(proxy_tpe, call)?;
            let empty = i.tpd.list(&[]);
            let span = i.tpd.span(t);
            Some(i.tpd.node(
                T::Inlined { call: None, bindings: empty, expansion: inner },
                span,
                Some(proxy_tpe),
                None,
            ))
        }
        (T::Ident { name }, Type::This(c)) if !name.is_type && is_cls(i, c) => {
            let span = i.tpd.span(t);
            Some(i.tpd.node(T::Ident { name }, span, Some(proxy_tpe), Some(proxy)))
        }
        (T::Ident { name }, Type::Sym(Some(_), s))
            if !name.is_type && !kept && prefix_is_cls && i.u.symbol(s).kind.is_term() =>
        {
            let span = i.tpd.span(t);
            let qualifier = i.singleton(proxy_tpe, Span::at(span.start()))?;
            let tpe = i.u.intern_type(Type::Sym(Some(proxy_tpe), s));
            Some(i.tpd.node(T::Select { qualifier, name }, span, Some(tpe), Some(s)))
        }
        _ => None,
    }
}
