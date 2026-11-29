// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeApplications.scala
//! Type aliases applied to wildcards (dotty's `appliedTo` with its `Reducer`): reducible when
//! each parameter of the alias occurs only as an argument of an applied type.

use super::Typer;
use tasty::{SymbolId, Type, TypeId, Universe};

impl Typer<'_> {
    /// Whether type alias `s` of a type lambda can be applied to wildcard arguments: its
    /// parameters occur in its right-hand side only as arguments of applied types.
    pub fn reduces_with_wildcards(&mut self, s: SymbolId) -> bool {
        self.complete(s);
        let info = self.u.info(s);
        let lambda = self.u.type_alias(info).unwrap_or(info);
        self.u.reduces_with_wildcards(lambda)
    }

    /// Alias `t` applied to wildcards and reduced, with its refinements of a wildcard bounded by it.
    pub fn bounded_refinements(&mut self, t: TypeId) -> TypeId {
        let t = self.u.dealias(t);
        bounded(self.u, t)
    }
}

fn bounded(u: &mut Universe, t: TypeId) -> TypeId {
    u.map_type(t, &mut |u, part| {
        let Type::Refined(parent, name, info) = *u.ty(part) else { return None };
        let b = u.type_alias(info)?;
        u.bounds(b)?;
        let parent = bounded(u, parent);
        Some(u.intern_type(Type::Refined(parent, name, b)))
    })
}
