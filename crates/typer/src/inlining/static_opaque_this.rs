// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//! The proxy of the `this` of a static object with opaque types or inside objects with some
//! (dotty's `computeThisBindings` with `accountForOpaques`).

use super::expand::Expansion;
use super::{Inlining, Unsupported};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{Span, TName};
use tasty::tags::OBJECT;
use tasty::{SymbolId, Type, TypeId, Universe};

impl Expansion<'_, '_> {
    /// Binds the proxy of the `this` of static object class `cls` with opaque types, reached through
    /// path `qt` if given, after `bound` proxies of others.
    pub fn static_opaque_this(
        &mut self,
        cls: SymbolId,
        qt: Option<TypeId>,
        bound: usize,
    ) -> Result<SymbolId, Unsupported> {
        let refused = self.err("inline call of an object with opaque types through a prefix that is no path");
        let source = self.i.u.source_module(cls).ok_or(refused)?;
        let qt = qt.or_else(|| static_object_path(self.i.u, cls)).ok_or(refused)?;
        if !self.i.is_singleton_path(qt) {
            return Err(refused);
        }
        let point = Span::at(self.i.tpd.span(self.call).point());
        if self.opaque_base(qt, None).is_none() {
            return self.this_through_opaques(cls, qt, (point, bound)).ok_or(refused);
        }
        let opaque = self.opaque_proxy(qt, None, point).ok_or(refused)?;
        self.open_path_prefixes(qt);
        let opaque_ref = self.i.u.intern_type(Type::Sym(None, opaque));
        let proxy = self.this_proxy_symbol(cls, opaque_ref);
        let name = self.i.u.symbol(source).name.clone();
        let ident = TName { name: self.i.names.intern(&name), is_type: false };
        let rhs = self.i.tpd.node(T::Ident { name: ident }, point, Some(opaque_ref), Some(opaque));
        self.bind_proxy(proxy, rhs, point, self.opaque_refs.len() + bound);
        Ok(proxy)
    }

    /// Binds the proxies of the `this` of the static objects among class `cls` and the classes
    /// around it that body `body` refers to, of each that declares opaque types or is inside an
    /// object of the run that does, innermost first, after `bound` proxies of others.
    pub fn bind_seen_static_objects(
        &mut self,
        cls: SymbolId,
        body: TNodeId,
        bound: usize,
    ) -> Result<Vec<(SymbolId, SymbolId)>, Unsupported> {
        let mut proxies = Vec::new();
        let mut object = Some(cls);
        while let Some(c) = object {
            let uses = self.i.u.is_static_module(c) && self.i.refers_to_this(body, c);
            let u = &self.i.u;
            if uses && (self.contains_tasty_opaques(c) || u.has_opaques(c) || u.sees_opaques(c)) {
                proxies.push((c, self.static_opaque_this(c, None, bound + proxies.len())?));
            }
            object = self.i.u.symbol(c).owner;
        }
        Ok(proxies)
    }

    /// Binds the proxy of the `this` of object class `cls` without opaque types, reached through path
    /// `qt` of objects with some, at `point` after `bound` others: the object, typed as selected
    /// on the `$proxyN` of its prefix (`Board_this: $proxy1.Board.type` of `object Board` beside
    /// `opaque type Board`), or `qt` itself if that is the `this` proxy of an inlined call around it.
    fn this_through_opaques(
        &mut self,
        cls: SymbolId,
        qt: TypeId,
        (point, bound): (Span, usize),
    ) -> Option<SymbolId> {
        self.open_path_prefixes(qt);
        let proxies = self.opaque_refs.clone();
        let seen = self.i.u.map_type(qt, &mut |u, part| {
            let p = proxy_of(u, &proxies, part)?;
            Some(u.intern_type(Type::Sym(None, p)))
        });
        let proxy = self.i.u.sym_of(qt).is_some_and(|s| !self.i.u.symbol(s).flags.has(OBJECT));
        if seen == qt && !proxy {
            return None;
        }

        self.object_this(cls, (qt, seen), (point, bound))
    }

    /// Binds the proxy of the `this` of object class `cls`, typed `seen`, at `point` after `bound`
    /// others: to `seen`, or to the object at path `qt` if it is the first and the call's prefix may
    /// have effects, as the initialiser of the object (dotty's `computeThisBindings`).
    pub fn object_this(
        &mut self,
        cls: SymbolId,
        (qt, seen): (TypeId, TypeId),
        (point, bound): (Span, usize),
    ) -> Option<SymbolId> {
        let mut fun = self.call;
        while let T::Apply { fun: f, .. } | T::TypeApply { fun: f, .. } = *self.i.tpd.tree(fun) {
            fun = f;
        }
        let pure = self.call_prefix(fun).is_some_and(|q| self.i.pure().is_pure_expr(q));
        let selected = self.i.u.this_of(seen).is_none();
        let rhs = self.i.singleton(if selected && (bound > 0 || pure) { seen } else { qt }, point)?;
        if selected {
            self.i.tpd.get_mut(rhs).tpe = Some(seen);
        }
        let proxy = self.this_proxy_symbol(cls, seen);
        self.bind_proxy(proxy, rhs, point, self.opaque_refs.len() + bound);
        Some(proxy)
    }
}

impl Inlining<'_> {
    /// Determines whether a leaf of `t` refers to the `this` of class `cls`, not only as the prefix
    /// of the class of another `this` (dotty's `registerLeaf`).
    pub fn refers_to_this(&mut self, t: TNodeId, cls: SymbolId) -> bool {
        let leaf = matches!(self.tpd.tree(t), T::This { .. } | T::Ident { .. } | T::TypeTree { .. });
        let tpe = self.tpd.get(t).tpe.filter(|_| leaf);
        tpe.is_some_and(|tpe| has_this(self.u, tpe, cls))
            || self.tpd.traversed(t).into_iter().any(|c| self.refers_to_this(c, cls))
    }
}

/// Determines whether the `this` of class `cls` is a part of `t` outside the class of another.
fn has_this(u: &mut Universe, t: TypeId, cls: SymbolId) -> bool {
    if let Some(c) = u.this_of(t) {
        return u.class_symbol(c) == Some(cls);
    }
    let parts: Vec<TypeId> = u.parts(t).collect();
    parts.into_iter().any(|p| has_this(u, p, cls))
}

/// Finds the proxy in `proxies` of path `r`, a static object under any of its paths.
pub fn proxy_of(u: &mut Universe, proxies: &[(TypeId, SymbolId)], r: TypeId) -> Option<SymbolId> {
    let object = u.sym_of(r).filter(|&s| u.symbol(s).flags.has(OBJECT));
    let class = object.and_then(|s| u.module_class(s));
    let is_static = class.is_some_and(|c| u.is_static_module(c));
    let same = |x: TypeId| x == r || is_static && u.sym_of(x) == object;
    proxies.iter().find(|&&(x, _)| same(x)).map(|&(_, p)| p)
}

/// Gives the path of the static object of class `cls` through the objects around it, as `Out.Ids`.
pub fn static_object_path(u: &mut Universe, cls: SymbolId) -> Option<TypeId> {
    let source = u.source_module(cls)?;
    match u.symbol(cls).owner.filter(|&o| u.is_static_module(o)) {
        Some(outer) => {
            let prefix = static_object_path(u, outer)?;
            Some(u.intern_type(Type::Sym(Some(prefix), source)))
        }
        None => Some(crate::defn::type_ref(u, source)),
    }
}
