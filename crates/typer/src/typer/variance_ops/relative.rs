// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/VarianceChecker.scala

use super::{BIVARIANT, COVARIANT, Checked, INVARIANT, Misplaced, VarianceOps, declared, flip};
use crate::sealed::is_contained_in;
use names::nme;
use syntax::ast::flags as f;
use tasty::{Kind, SymbolId, Type, TypeId};

impl VarianceOps<'_> {
    /// Determines the variance of an occurrence of type parameter `tvar` in the type of `base`,
    /// seen from the definition of `tvar`: `v` changed along the owners of `base` up to the owner
    /// of `tvar` (dotty's `relativeVariance`). A parameter of a method of class `C[+A]` is seen
    /// contravariantly; a private local member's type is not checked, so bivariant.
    pub fn relative_variance(&mut self, tvar: SymbolId, mut base: SymbolId, mut v: u8) -> u8 {
        let towner = self.u.symbol(tvar).owner;
        loop {
            if Some(base) == towner {
                return v;
            }
            let Some(owner) = self.u.symbol(base).owner else { return BIVARIANT };
            let (kind, owner_kind) = (self.u.symbol(base).kind, self.u.symbol(owner).kind);
            let param = matches!(kind, Kind::Param | Kind::TypeParam);
            if param && owner_kind.is_term() && !self.syms.flags_of(owner).is_all_of(f::PRIVATE_LOCAL) {
                let outer = self.u.symbol(owner).owner;
                let ctor = self.u.symbol(owner).name == nme::CONSTRUCTOR;
                let outer = if ctor { outer.and_then(|o| self.u.symbol(o).owner) } else { outer };
                let Some(outer) = outer else { return BIVARIANT };
                (base, v) = (outer, flip(v));
            } else if owner_kind.is_term()
                || owner_kind == Kind::Package
                || self.syms.flags_of(base).is_all_of(f::PRIVATE_LOCAL)
            {
                return BIVARIANT;
            } else if kind == Kind::Type
                && (self.syms.flags_of(base).is(f::OPAQUE) || self.u.alias_of(base).is_some())
            {
                (base, v) = (owner, 0);
            } else {
                base = owner;
            }
        }
    }

    /// `tvar` with the variance required of it where it occurs at variance `v` in the type of
    /// `base`, if its own is not that (dotty's `checkVarianceOfSymbol`).
    pub fn misplaced_symbol(&mut self, tvar: SymbolId, base: SymbolId, v: i8) -> Option<Misplaced> {
        let relative = self.relative_variance(tvar, base, COVARIANT);
        if relative == BIVARIANT {
            return None;
        }
        let required = match v {
            1 => relative,
            -1 => flip(relative),
            _ => INVARIANT,
        };
        (declared(self.u, tvar) & required == 0).then_some(Misplaced::Class(tvar, required))
    }

    /// `misplaced` for reference `t` with prefix `prefix` in the type of definition `base`.
    pub fn misplaced_ref(
        &mut self,
        base: SymbolId,
        t: TypeId,
        prefix: Option<TypeId>,
        v: i8,
        depth: u32,
    ) -> Option<Misplaced> {
        let checked = Checked::Definition(base);
        if let Some(s) = self.u.referenced(t).or_else(|| self.rec_member(t)) {
            let owner = self.u.symbol(s).owner;
            if declared(self.u, s) != INVARIANT && owner.is_some_and(|o| is_contained_in(self.u, base, o)) {
                return self.misplaced_symbol(s, base, v);
            }
            if let Some(alias) = self.u.alias_of(s)
                && !self.u.is_match(alias)
            {
                if self.followed.contains(&s) {
                    return Some(Misplaced::Cyclic);
                }
                self.followed.push(s);
                let found = self.misplaced(checked, alias, v, depth + 1);
                self.followed.pop();
                return found;
            }
        }
        prefix.and_then(|p| self.misplaced(checked, p, v.max(0), depth + 1))
    }

    /// Resolves type reference `t` through the `this` of an enclosing recursive type, as
    /// `z.T` in `{z => C { type X <: z.T }}`, to the member of that type.
    fn rec_member(&mut self, t: TypeId) -> Option<SymbolId> {
        let Type::TypeRef(p, name) = *self.u.ty(t) else { return None };
        let Type::RecThis(b) = *self.u.ty(p) else { return None };
        let &(_, rec) = self.recs.iter().rev().find(|(r, _)| *r == b)?;
        self.u.resolve(rec, name, true)
    }
}
