// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//! The proxy of the `this` of a static object with opaque types for an inline call inside the
//! object (dotty's `canElideThis`, `registerType` and `computeThisBindings`).

use super::Unsupported;
use super::expand::Expansion;
use super::static_opaque_this::static_object_path;
use crate::tpd::TNodeId;
use syntax::ast::Span;
use tasty::{SymbolId, Type, TypeId, Universe};

impl Expansion<'_, '_> {
    /// Whether the prefix of call reference `fun` of method `meth` is the `this` of `module`:
    /// written as such, or left out in a method of `module`.
    pub fn prefix_is_this_of(&mut self, fun: TNodeId, meth: SymbolId, module: SymbolId) -> bool {
        let Some(q) = self.call_prefix(fun) else { return self.i.u.symbol(meth).owner == Some(module) };
        let qt = self.i.tpd.tpe(q);
        self.i.u.this_of(qt).and_then(|c| self.i.u.class_symbol(c)) == Some(module)
    }

    /// Whether the expansion keeps references to static members through static prefixes: among
    /// the proxies `this`, one of a static object's, and no `$proxyN` (dotty's `StopAt.Static` when
    /// `opaqueProxies` is empty).
    pub fn stops_at_static(&self, this: &[(SymbolId, SymbolId)]) -> bool {
        self.opaque_refs.is_empty() && this.iter().any(|&(cls, _)| self.i.u.is_static_owner(cls))
    }

    /// Binds the proxies `C$_this` of the `this` of static object class `module` and of the objects
    /// in it around the method of the call that body `body` refers to, innermost first, for a call
    /// inside `module` through another prefix: `Ids$_this` and `Test$_this` for `Ids.one` inside
    /// `object Test { opaque type V = Int; object Ids }`.
    pub fn bind_inner_opaque_this(
        &mut self,
        (module, meth): (SymbolId, SymbolId),
        body: TNodeId,
    ) -> Result<Vec<(SymbolId, SymbolId)>, Unsupported> {
        let point = Span::at(self.i.tpd.span(self.call).point());
        let mut proxies = Vec::new();
        let mut object = self.i.u.symbol(meth).owner;
        while let Some(c) = object {
            if self.i.u.is_static_module(c) && self.i.refers_to_this(body, c) {
                let refused = self.err("object reference");
                let path = static_object_path(self.i.u, c).ok_or(refused)?;
                let seen = object_inside(self.i.u, module, c).ok_or(refused)?;
                let proxy = self.object_this(c, (path, seen), (point, proxies.len())).ok_or(refused)?;
                proxies.push((c, proxy));
            }
            object = self.i.u.symbol(c).owner.filter(|_| c != module);
        }
        Ok(proxies)
    }
}

/// Gives the path of the object of class `cls` from the `this` of class `module` around it.
fn object_inside(u: &mut Universe, module: SymbolId, cls: SymbolId) -> Option<TypeId> {
    if cls == module {
        let class = u.intern_type(Type::Sym(None, module));
        return Some(u.intern_type(Type::This(class)));
    }
    let outer = u.symbol(cls).owner?;
    let prefix = object_inside(u, module, outer)?;
    let source = u.source_module(cls)?;
    Some(u.intern_type(Type::Sym(Some(prefix), source)))
}
