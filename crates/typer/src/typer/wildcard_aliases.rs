// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeApplications.scala
//! Type aliases applied to wildcards (dotty's `appliedTo` with its `Reducer`).

use super::Typer;
use tasty::{Kind, Type, TypeId, Universe};

impl Typer<'_> {
    /// Determines whether `tycon[args]`, with a wildcard among `args`, is an alias of the unit that
    /// is replaced by its right-hand side, as `In[?, Int]` of `type In[X, Y] = Map[X, Y => Y]`: not
    /// one `is_unreducible_wild` refuses nor one of a match type, which stays applied.
    pub fn reduces_with_wildcards(&mut self, tycon: TypeId, args: &[TypeId]) -> bool {
        let Some(s) = self.u.sym_of(tycon) else { return false };
        if self.u.symbol(s).kind != Kind::Type
            || !self.syms.flags.contains_key(&s)
            || !args.iter().any(|&a| self.u.bounds(a).is_some())
            || self.is_unreducible_wild(tycon, args)
        {
            return false;
        }
        let dealiased = self.u.dealias(tycon);
        self.u.lambda(dealiased).is_some_and(|l| !matches!(self.u.ty(l.result), Type::Match { .. }))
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
