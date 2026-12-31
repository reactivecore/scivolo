// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//! The proxies `$proxyN` of the objects with opaque types that an inline call's arguments or
//! prefix refer to, and the proxy of the `this` of a static object with opaque types read from
//! TASTy bound to one (dotty's `mapOpaquesInValueArg`, `addOpaqueProxies`,
//! `accountForOpaques`, `canElideThis` on `seesOpaques`).

use super::Unsupported;
use super::expand::Expansion;
use super::static_opaque_this::proxy_of;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::Span;
use tasty::tags::{INLINE, OPAQUE, SYNTHETIC};
use tasty::{Flags, Kind, SymbolId, Type, TypeId};

impl Expansion<'_, '_> {
    /// Binds a `$proxyN` to each object with opaque types enclosing method `meth` that the
    /// widened types of the call's value arguments refer to, in order, and records the type
    /// each argument is cast to: its type and its widened type with the proxies in place.
    pub fn bind_arg_opaques(&mut self, meth: SymbolId) {
        for arg in self.value_args() {
            let tpe = self.i.tpd.tpe(arg);
            let widened = self.i.u.widen(tpe);
            let dealiased = self.i.u.dealias(widened);
            let mut refs = Vec::new();
            self.i.u.for_each_part(dealiased, &mut |u, part| {
                if let Some(s) = u.sym_of(part)
                    && u.symbol(s).kind.is_term()
                    && !refs.contains(&part)
                {
                    refs.push(part);
                }
            });
            let span = self.i.tpd.span(arg);
            for r in refs {
                self.opaque_proxy(r, Some(meth), span);
            }
            if self.opaque_refs.is_empty() {
                continue;
            }
            let proxies = self.opaque_refs.clone();
            let mapped = self.i.u.map_type(dealiased, &mut |u, part| {
                let (_, p) = proxies.iter().find(|&&(r, _)| r == part)?;
                Some(u.intern_type(Type::Sym(None, *p)))
            });
            if mapped != dealiased {
                let both = self.i.u.intern_type(Type::And(tpe, mapped));
                self.opaque_args.push((arg, both));
            }
        }
    }

    /// Casts argument `arg` of parameter `p`, at `span`, to the type `bind_arg_opaques` recorded for
    /// it, if any. That of an inline parameter gets the type dotty simplifies the intersection to:
    /// `M.o` for `M.o & $proxy1.O`, `List[$proxy1.O]` for `List[M.O] & List[$proxy1.O]`. The
    /// arguments of a repeated parameter `xs: O*` are cast as a `Seq`.
    pub fn opaque_cast(&mut self, p: SymbolId, arg: TNodeId, span: Span) -> Result<TNodeId, Unsupported> {
        let Some(&(_, mut both)) = self.opaque_args.iter().find(|&&(a, _)| a == arg) else { return Ok(arg) };
        let (arg, tpe) = self.unrepeated(arg)?;
        if let Type::And(_, exposed) = *self.i.u.ty(both)
            && let Some(seq) = self.i.seq_of_repeated(exposed)
        {
            both = self.i.u.intern_type(Type::And(tpe, seq));
        }
        let cast = self.i.cast(arg, both)?;
        if let T::TypeApply { args, .. } = *self.i.tpd.tree(cast) {
            let tpt = self.i.tpd.items(args)[0];
            self.i.tpd.get_mut(tpt).span = span.end_pos();
        }
        self.arg_span.insert(p, self.i.tpd.span(cast));
        if self.i.u.symbol(p).flags.has(INLINE)
            && let Type::And(own, exposed) = *self.i.u.ty(both)
        {
            let simplified = if self.i.u.is_singleton(own) { own } else { exposed };
            self.i.tpd.get_mut(cast).tpe = Some(simplified);
        }
        Ok(cast)
    }

    /// The proxy of the `this` of static object class `cls` with opaque types, whose member
    /// `meth` the call reaches through prefix `prefix` and whose `this` body `body` refers to,
    /// bound to the `$proxyN` of the prefix, and those of the objects with opaque types around `cls`
    /// whose `this` it refers to (`opaque type Meters` beside `object Meters`). An `impure` prefix, as
    /// `Out.in` for `def in: In.type = In`, binds the `this` of `cls` to the object, not to the
    /// prefix, also if `body` does not refer to it. None if the call is inside `cls` or `cls` sees no
    /// opaque types.
    pub fn bind_static_opaque_this(
        &mut self,
        (cls, meth): (SymbolId, SymbolId),
        body: TNodeId,
        (prefix, impure): (Option<TNodeId>, bool),
    ) -> Result<Vec<(SymbolId, SymbolId)>, Unsupported> {
        let Some(q) = prefix else { return Ok(Vec::new()) };
        let qt = self.i.tpd.tpe(q);
        let this_prefix = self.i.u.this_of(qt).is_some();
        let (mut uses, mut outers) = (false, Vec::new());
        self.i.this_refs(body, cls, &mut uses, &mut outers);
        let own = self.i.u.has_opaques(cls);
        let opaques =
            self.sees_tasty_opaques(cls) || impure && (own && !uses || !own && self.i.u.sees_opaques(cls));
        if this_prefix || !opaques || !encloses(self, cls, meth) {
            return Ok(Vec::new());
        }
        let mut proxies = Vec::new();
        if uses || impure {
            let path = Some(qt).filter(|_| !impure);
            proxies.push((cls, self.static_opaque_this(cls, path, 0)?));
        }
        if let Some(outer) = self.i.u.symbol(cls).owner {
            proxies.extend(self.bind_seen_static_objects(outer, body, proxies.len())?);
        }
        Ok(proxies)
    }

    /// The `$proxyN` of path `r` if it refers to an object with opaque types, one enclosing
    /// `within` if given, bound after the others at `span`.
    pub fn opaque_proxy(&mut self, r: TypeId, within: Option<SymbolId>, span: Span) -> Option<SymbolId> {
        if let Some(p) = proxy_of(self.i.u, &self.opaque_refs, r) {
            return Some(p);
        }
        let cls = self.opaque_base(r, within)?;
        let point = Span::at(span.start());
        let refined = self.i.opaques_exposed(r, cls);
        let rhs = self.i.singleton(r, point)?;
        let rhs = self.i.cast(rhs, refined).ok()?;
        let name = self.i.fresh_name("", names::name_kinds::INLINE_BINDER);
        let text = self.i.names.text(name).to_owned();
        let proxy = self.local(text, Flags::default().with(SYNTHETIC), refined);
        let at = self.opaque_refs.len();
        self.bind_proxy(proxy, rhs, point, at);
        self.i.tpd.get_mut(self.bindings[at]).span = self.i.tpd.span(self.call);
        self.opaque_refs.push((r, proxy));
        Some(proxy)
    }

    /// Binds a `$proxyN` of each prefix of path `path` that refers to an object with opaque types,
    /// innermost first (dotty's `addOpaqueProxies` of the parts of a `this` proxy's type).
    pub fn open_path_prefixes(&mut self, path: TypeId) {
        let point = Span::at(self.i.tpd.span(self.call).point());
        let mut prefix = self.i.u.sym_ref(path).and_then(|(p, _)| p);
        while let Some(p) = prefix {
            let term = self.i.u.sym_of(p).is_some_and(|s| self.i.u.symbol(s).kind.is_term());
            if term && self.opaque_base(p, None).is_some() {
                self.opaque_proxy(p, None, point);
            }
            prefix = self.i.u.sym_ref(p).and_then(|(q, _)| q);
        }
    }

    /// Finds the first base class of the class of path `r` that declares opaque types and encloses
    /// `within` if given.
    pub fn opaque_base(&mut self, r: TypeId, within: Option<SymbolId>) -> Option<SymbolId> {
        let class = self.i.path_class(r)?;
        let bases = self.i.u.linearization(class);
        bases.into_iter().find(|&c| {
            let opaques = self.contains_tasty_opaques(c) || self.i.u.has_opaques(c);
            opaques && within.is_none_or(|m| encloses(self, c, m))
        })
    }

    /// Whether class `c` declares opaque types, read from TASTy (dotty's `containsOpaques`).
    pub fn contains_tasty_opaques(&self, c: SymbolId) -> bool {
        let s = self.i.u.symbol(c);
        s.kind == Kind::Class && s.flags.has(OPAQUE) && !self.i.u.has_opaques(c)
    }

    /// Whether class `c` or an object class enclosing it declares opaque types read from TASTy
    /// (dotty's `seesOpaques`).
    fn sees_tasty_opaques(&self, c: SymbolId) -> bool {
        let mut o = Some(c);
        while let Some(x) = o.filter(|&x| self.i.u.symbol(x).kind == Kind::Class) {
            if self.contains_tasty_opaques(x) {
                return true;
            }
            if !self.i.u.is_module_class(x) {
                return false;
            }
            o = self.i.u.symbol(x).owner;
        }
        false
    }

    /// The value arguments of the call, clause by clause.
    fn value_args(&self) -> Vec<TNodeId> {
        let (mut t, mut clauses) = (self.call, Vec::new());
        loop {
            match *self.i.tpd.tree(t) {
                T::Apply { fun, args } => {
                    clauses.push(self.i.tpd.items(args).to_vec());
                    t = fun;
                }
                T::TypeApply { fun, .. } => t = fun,
                _ => break,
            }
        }
        let unnamed = |a: TNodeId| match *self.i.tpd.tree(a) {
            T::NamedArg { arg, .. } => arg,
            _ => a,
        };
        clauses.into_iter().rev().flatten().map(unnamed).collect()
    }
}

/// Whether `inner` is `outer` or owned by it, transitively.
fn encloses(e: &Expansion<'_, '_>, outer: SymbolId, inner: SymbolId) -> bool {
    std::iter::successors(Some(inner), |&s| e.i.u.symbol(s).owner).any(|s| s == outer)
}
