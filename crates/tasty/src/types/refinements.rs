// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The type members refinements give a path's type (dotty's `goRefined`), and types without
//! their refinements.

use super::{Binder, NameId, Type, TypeId};
use crate::{Kind, SymbolId, Universe};
use names::nme;

/// How many steps finding a refinement takes at most.
const MAX_STEPS: u32 = 64;

impl Universe {
    /// `t` with the `this` of each recursive type of `binders` replaced by `by` (dotty's
    /// `substRecThis`).
    pub fn rec_this_replaced(&mut self, t: TypeId, binders: &[Binder], by: TypeId) -> TypeId {
        let this: Vec<TypeId> = binders.iter().map(|&b| self.intern_type(Type::RecThis(b))).collect();
        self.map_type(t, &mut |_, x| this.contains(&x).then_some(by))
    }

    /// Determines the info refinements of `prefix`'s widened type give type member `name`, a member
    /// that need not have a symbol: its alias, or the bounds of all of them met, as `A & B` for
    /// `{ type T <: A } { type T <: B }` (dotty's `goRefined`).
    pub fn refinement_named(&mut self, prefix: TypeId, name: NameId) -> Option<TypeId> {
        self.remembered_refinement(prefix, (name, true), |u| {
            u.type_refinement_in(prefix, name, &mut Vec::new())
        })
    }

    /// `refinement_named`, with each type of `bounded` already replaced by what it stands for or its
    /// upper bound, as `A` with `A <: A & { type R }`.
    fn type_refinement_in(
        &mut self,
        prefix: TypeId,
        name: NameId,
        bounded: &mut Vec<TypeId>,
    ) -> Option<TypeId> {
        let mut t = self.widen(prefix);
        let mut recs = Vec::new();
        let mut outer: Option<TypeId> = None;
        for _ in 0..MAX_STEPS {
            let tpe = *self.ty(t);
            match tpe {
                Type::Refined(p, n, info)
                    if n == name && matches!(self.ty(info), Type::Alias(_) | Type::Bounds(..)) =>
                {
                    let info = self.rec_this_replaced(info, &recs, prefix);
                    let met = outer.map_or(info, |o| self.type_bounds_and(info, o));
                    if matches!(self.ty(met), Type::Alias(_)) {
                        return Some(met);
                    }
                    (outer, t) = (Some(met), p);
                }
                Type::Rec(b, p) => {
                    recs.push(b);
                    t = p;
                }
                Type::Refined(p, ..) | Type::Annotated(p, _) | Type::Flexible(p) => t = p,
                Type::And(a, b) => {
                    let a = self.type_refinement_in(a, name, bounded);
                    let b = self.type_refinement_in(b, name, bounded);
                    let met = match (a, b) {
                        (Some(a), Some(b)) => Some(self.type_bounds_and(a, b)),
                        _ => a.or(b),
                    };
                    return match (met, outer) {
                        (Some(met), Some(o)) => Some(self.type_bounds_and(met, o)),
                        _ => met.or(outer),
                    };
                }
                _ if bounded.contains(&t) => return outer,
                _ => {
                    bounded.push(t);
                    let Some(upper) = self.upper_step(t) else { return outer };
                    t = upper;
                }
            }
        }
        outer
    }

    /// Finds what `t` stands for or is bounded by: an alias's right-hand side, the upper bound of
    /// bounds or of an abstract type or type parameter, also an applied one, as `Box[Int]` for
    /// `F[Int]` with `F[X] <: Box[X]`, or one only a refinement declares, as `x.I` for
    /// `x: AnyRef { type I <: Box[Int] }`.
    pub fn upper_step(&mut self, t: TypeId) -> Option<TypeId> {
        let applied = self.applied(t).map(|(tycon, args)| (tycon, args.to_vec()));
        if let Some((tycon, args)) = &applied
            && self.is_abstract_ref(*tycon)
        {
            return self.expand_upper(*tycon, args);
        }
        let dealiased = self.dealias(t);
        if dealiased != t {
            return Some(dealiased);
        }
        match (*self.ty(t), applied) {
            (Type::Bounds(_, hi), _) => Some(hi),
            (_, Some((tycon, args))) => self.expand_upper(tycon, &args),
            (Type::TypeRef(p, name), _) => match self.resolve_ref(t) {
                Some(s) => {
                    let named = self.intern_type(Type::Sym(Some(p), s));
                    self.abstract_upper(named)
                }
                None => self.refinement_named(p, name).and_then(|i| self.bounds(i)).map(|(_, hi)| hi),
            },
            _ => self.abstract_upper(t),
        }
    }

    /// Whether `t` refers to an abstract type member, not an opaque type or alias.
    fn is_abstract_ref(&mut self, t: TypeId) -> bool {
        let Some((_, s)) = self.sym_ref(t) else { return false };
        let sym = self.symbol(s);
        if sym.kind != Kind::Type || sym.flags.has(crate::tags::OPAQUE) {
            return false;
        }
        let info = self.info(s);
        matches!(self.ty(info), Type::Bounds(..))
    }

    /// Intersects type bounds or aliases `a` and `b`: the one within the other, else the bounds
    /// from the union of their lower to the intersection of their upper bounds (dotty's
    /// `TypeBounds.&`), so `= A` and `<: Int` meet as `>: A <: A & Int`.
    pub fn type_bounds_and(&mut self, a: TypeId, b: TypeId) -> TypeId {
        let ((lx, hx), (ly, hy)) = (self.bounds_or_alias(a), self.bounds_or_alias(b));
        if self.is_subtype(lx, ly) && self.is_subtype(hy, hx) {
            return b;
        }
        if self.is_subtype(ly, lx) && self.is_subtype(hx, hy) {
            return a;
        }
        let (lo, hi) = (self.lub(lx, ly), self.glb(hx, hy));
        self.intern_type(Type::Bounds(lo, hi))
    }

    /// The lower and upper bound of bounds or alias `t`.
    fn bounds_or_alias(&self, t: TypeId) -> (TypeId, TypeId) {
        match *self.ty(t) {
            Type::Bounds(lo, hi) => (lo, hi),
            Type::Alias(x) => (x, x),
            _ => (t, t),
        }
    }

    /// The upper bound of abstract type or type parameter reference `t`, seen from its prefix.
    pub fn abstract_upper(&mut self, t: TypeId) -> Option<TypeId> {
        let (prefix, s) = self.sym_ref(t)?;
        if !matches!(self.symbol(s).kind, Kind::Type | Kind::TypeParam) {
            return None;
        }
        let info = match prefix {
            Some(p) => self.member_info(p, s),
            None => self.info(s),
        };
        self.bounds(info).map(|(_, hi)| hi)
    }

    /// `t` without its refinements, and whether one of them refines a term member.
    pub fn without_refinements(&mut self, mut t: TypeId) -> (TypeId, bool) {
        let mut term = false;
        while let Type::Refined(p, _, info) = *self.ty(t) {
            term |= !matches!(self.ty(info), Type::Alias(_) | Type::Bounds(..));
            t = p;
        }
        (t, term)
    }

    /// The method type a refinement of `prefix`'s widened type gives `apply` method `s` of a
    /// function class if its result refers to its parameters (a dependent function type).
    pub fn dependent_refinement(&mut self, prefix: TypeId, s: SymbolId) -> Option<TypeId> {
        let sym = self.symbol(s);
        let function = |n: &str| n.starts_with("Function") || n.starts_with("ContextFunction");
        if sym.kind != Kind::Def
            || sym.name != nme::APPLY
            || !sym.owner.is_some_and(|o| function(&self.symbol(o).name))
        {
            return None;
        }
        let apply = self.intern_name(nme::APPLY);
        let info = self.term_refinement_named(prefix, apply)?;
        let Type::Method { binder, result, .. } = *self.ty(info) else { return None };
        let own = |u: &Self, x| matches!(*u.ty(x), Type::Param(b, _) if b == binder);
        self.any_part(result, &mut |u, x| own(u, x)).then_some(info)
    }
}
