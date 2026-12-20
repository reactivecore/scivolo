// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//! The proxy of the `this` of a static object with opaque types or inside objects with some
//! (dotty's `computeThisBindings` with `accountForOpaques`).

use super::Unsupported;
use super::expand::Expansion;
use crate::tpd::Tree as T;
use syntax::ast::{Span, TName};
use tasty::{SymbolId, Type, TypeId};

impl Expansion<'_, '_> {
    /// Binds the proxy of the `this` of static object class `cls` with opaque types, reached through
    /// path `qt` if given.
    pub fn static_opaque_this(&mut self, cls: SymbolId, qt: Option<TypeId>) -> Result<SymbolId, Unsupported> {
        let refused = self.err("inline call of an object with opaque types through a prefix that is no path");
        let source = self.i.u.source_module(cls).ok_or(refused)?;
        let qt = qt.unwrap_or_else(|| crate::defn::type_ref(self.i.u, source));
        if !self.i.is_singleton_path(qt) {
            return Err(refused);
        }
        let point = Span::at(self.i.tpd.span(self.call).point());
        if self.opaque_base(qt, None).is_none() {
            return self.this_through_opaques(cls, qt, point).ok_or(refused);
        }
        let opaque = self.opaque_proxy(qt, None, point).ok_or(refused)?;
        let opaque_ref = self.i.u.intern_type(Type::Sym(None, opaque));
        let proxy = self.this_proxy_symbol(cls, opaque_ref);
        let name = self.i.u.symbol(source).name.clone();
        let ident = TName { name: self.i.names.intern(&name), is_type: false };
        let rhs = self.i.tpd.node(T::Ident { name: ident }, point, Some(opaque_ref), Some(opaque));
        self.bind_proxy(proxy, rhs, point, self.opaque_refs.len());
        Ok(proxy)
    }

    /// Binds the proxy of the `this` of object class `cls` without opaque types, reached through path
    /// `qt` of objects with some, at `point`: the object selected on the `$proxyN` of its prefix,
    /// as `Board_this = $proxy1.Board` of `object Board` beside `opaque type Board`.
    fn this_through_opaques(&mut self, cls: SymbolId, qt: TypeId, point: Span) -> Option<SymbolId> {
        self.open_path_prefixes(qt);
        let proxies = self.opaque_refs.clone();
        let seen = self.i.u.map_type(qt, &mut |u, part| {
            let (_, p) = proxies.iter().find(|&&(r, _)| r == part)?;
            Some(u.intern_type(Type::Sym(None, *p)))
        });
        if seen == qt {
            return None;
        }

        let rhs = self.i.singleton(seen, point)?;
        let proxy = self.this_proxy_symbol(cls, seen);
        self.bind_proxy(proxy, rhs, point, self.opaque_refs.len());
        Some(proxy)
    }
}
