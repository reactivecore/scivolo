//! The types of a mismatch that dotty would not form or not compare as the typer does, so that the
//! mismatch is refused rather than reported as dotty's error.

use super::Typer;
use crate::ctx::Ctx;
use tasty::{Kind, SymbolId, Type, TypeId, TypeVars};

impl Typer<'_> {
    /// Tells whether the mismatch of `found` and `pt` at `ctx` may be the typer's own: either,
    /// or the bounds of a type variable in them, holds a class type parameter outside its class
    /// (`Free.this.A`); either holds a match type that may still reduce or an intersection of
    /// `Nothing` and a member of an applied type; `found` a plain type alias applied to a wildcard (`Union[? <: L]`, which dotty
    /// expands) or an intersection or union of type variables (`?A & ?B`); both hold a recursive
    /// refinement (`C { type B; val y: this.B }`); or both show as the same type, with no two
    /// type symbols of one name.
    pub fn mismatch_doubtful(&mut self, found: TypeId, pt: TypeId, ctx: Ctx) -> bool {
        let widened = self.u.widen(found);
        let found = self.zonk(widened);
        let pt = self.zonk(pt);
        let found_parts = self.type_parts(found);
        let pt_parts = self.type_parts(pt);
        let mut parts = [found_parts.clone(), pt_parts.clone()].concat();
        let bounds = self.var_bound_parts(&parts);
        parts.extend(bounds);

        let escaped = parts.iter().any(|&p| self.is_class_param_outside(p, ctx.owner));
        let reducible = parts.iter().any(|&p| self.is_ground_match(p) || self.is_and_nothing(p));
        let unexpanded = found_parts.iter().any(|&p| self.is_wild_alias_application(p) || self.joins_vars(p));
        let rec = |t: &mut Self, parts: &[TypeId]| parts.iter().any(|&p| matches!(t.u.ty(p), Type::Rec(..)));
        let recursive = rec(self, &found_parts) && rec(self, &pt_parts);
        if escaped || reducible || unexpanded || recursive {
            return true;
        }
        let same = self.u.show(found) == self.u.show(pt);
        same && self.distinct_names(&[found, pt])
    }

    /// Collects the parts of the bounds of the open type variables among `parts`.
    fn var_bound_parts(&mut self, parts: &[TypeId]) -> Vec<TypeId> {
        let vars: Vec<_> = parts.iter().filter_map(|&p| self.u.var(p)).collect();
        let open = vars.into_iter().filter(|&v| TypeVars::instance(&self.constraint, v).is_none());
        let bounds: Vec<_> = open.map(|v| TypeVars::bounds(&self.constraint, v)).collect();
        let mut out = Vec::new();
        for (lo, hi) in bounds {
            out.extend(self.type_parts(lo));
            out.extend(self.type_parts(hi));
        }
        out
    }

    /// Tells whether `t` is an intersection of `Nothing` and a member of an applied type
    /// (`Nothing & C[A]#D`), which dotty simplifies to `Nothing`.
    fn is_and_nothing(&mut self, t: TypeId) -> bool {
        let Type::And(a, b) = *self.u.ty(t) else { return false };
        let nothing = Some(self.u.defn().nothing);
        let projection = |t: &mut Self, x: TypeId| {
            let x = t.u.applied(x).map_or(x, |(f, _)| f);
            let (Type::Sym(Some(pre), _) | Type::TypeRef(pre, _)) = *t.u.ty(x) else { return false };
            t.u.applied(pre).is_some()
        };
        (self.u.class_symbol(a) == nothing && projection(self, b))
            || (self.u.class_symbol(b) == nothing && projection(self, a))
    }

    /// Tells whether `t` is an intersection or union of type variables.
    fn joins_vars(&mut self, t: TypeId) -> bool {
        let (Type::And(a, b) | Type::Or(a, b, _)) = *self.u.ty(t) else { return false };
        self.u.var(a).is_some() && self.u.var(b).is_some()
    }

    /// Tells whether `t` applies a type alias whose right-hand side is no match type to a
    /// wildcard argument.
    fn is_wild_alias_application(&mut self, t: TypeId) -> bool {
        let Some((tycon, args)) = self.u.applied(t).map(|(f, a)| (f, a.to_vec())) else { return false };
        let alias = self.u.sym_of(tycon).is_some_and(|s| self.u.symbol(s).kind == Kind::Type);
        if !alias || !args.iter().any(|&a| matches!(self.u.ty(a), Type::Bounds(..))) {
            return false;
        }
        self.u.expand(tycon, &args).is_some_and(|e| !matches!(self.u.ty(e), Type::Match { .. }))
    }

    /// Tells whether `t` refers to a type parameter of a class through its `this` at `owner`,
    /// which that class does not enclose.
    fn is_class_param_outside(&mut self, t: TypeId, owner: SymbolId) -> bool {
        let Type::Sym(Some(pre), s) = *self.u.ty(t) else { return false };
        let Some(class) = self.u.this_of(pre).and_then(|c| self.u.class_symbol(c)) else { return false };
        if self.u.symbol(s).kind != Kind::TypeParam || self.u.symbol(s).owner != Some(class) {
            return false;
        }
        let mut at = Some(owner);
        while let Some(o) = at {
            if o == class {
                return false;
            }
            at = self.u.symbol(o).owner;
        }
        true
    }
}
