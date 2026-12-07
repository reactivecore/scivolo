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
    /// The info a refinement of `prefix`'s widened type gives type member `s`.
    pub fn refinement_info(&mut self, prefix: TypeId, s: SymbolId) -> Option<TypeId> {
        if self.symbol(s).kind != Kind::Type {
            return None;
        }
        let name = self.interned_name(s);
        self.refinement_named(prefix, name)
    }

    /// Meets `own`, the info of type member `s` seen from `prefix`, with a refinement of the
    /// prefix's widened type (dotty's `goRefined`): the refinement's alias, else `own` if it is an
    /// alias, else the bounds of both met.
    pub fn refinement_met(&mut self, prefix: TypeId, s: SymbolId, own: TypeId) -> TypeId {
        let Some(refined) = self.refinement_info(prefix, s) else { return own };
        match (*self.ty(refined), *self.ty(own)) {
            (Type::Alias(_), _) => refined,
            (Type::Bounds(..), Type::Bounds(..)) => self.type_bounds_and(own, refined),
            _ => own,
        }
    }

    /// `t` with the `this` of each recursive type of `binders` replaced by `by` (dotty's
    /// `substRecThis`).
    pub fn rec_this_replaced(&mut self, t: TypeId, binders: &[Binder], by: TypeId) -> TypeId {
        let this: Vec<TypeId> = binders.iter().map(|&b| self.intern_type(Type::RecThis(b))).collect();
        self.map_type(t, &mut |_, x| this.contains(&x).then_some(by))
    }

    /// The info a refinement of `prefix`'s widened type gives type member `name`, a member
    /// that need not have a symbol: its bounds or alias.
    pub fn refinement_named(&mut self, prefix: TypeId, name: NameId) -> Option<TypeId> {
        let mut t = self.widen(prefix);
        let mut recs = Vec::new();
        for _ in 0..MAX_STEPS {
            let tpe = *self.ty(t);
            match tpe {
                Type::Refined(_, n, info)
                    if n == name && matches!(self.ty(info), Type::Alias(_) | Type::Bounds(..)) =>
                {
                    return Some(self.rec_this_replaced(info, &recs, prefix));
                }
                Type::Rec(b, p) => {
                    recs.push(b);
                    t = p;
                }
                Type::Refined(p, ..) | Type::Annotated(p, _) | Type::Flexible(p) => t = p,
                Type::And(a, b) => {
                    let (a, b) = (self.refinement_named(a, name), self.refinement_named(b, name));
                    let (Some(a), Some(b)) = (a, b) else { return a.or(b) };
                    return Some(self.type_bounds_and(a, b));
                }
                Type::Applied(tycon, args) if self.is_abstract_ref(tycon) => {
                    let args = self.types_of(args).to_vec();
                    t = self.expand_upper(tycon, &args)?;
                }
                _ => match self.dealias(t) {
                    d if d != t => t = d,
                    _ => t = self.abstract_upper(t)?,
                },
            }
        }
        None
    }

    /// Intersects type bounds or aliases `a` and `b`: the one within the other, else the bounds
    /// from the union of their lower to the intersection of their upper bounds (dotty's
    /// `TypeBounds.&`), so `= A` and `<: Int` meet as `>: A <: A & Int`.
    fn type_bounds_and(&mut self, a: TypeId, b: TypeId) -> TypeId {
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

    /// The info a refinement of `prefix`'s widened type gives term member `name`.
    pub fn term_refinement_named(&mut self, prefix: TypeId, name: NameId) -> Option<TypeId> {
        let t = self.widen(prefix);
        self.term_refinement_of(prefix, t, name)
    }

    /// Finds the info a refinement of `t`, a type of `prefix`, gives term member `name`, the `this`
    /// of a recursive refinement replaced by `prefix` (dotty's `substRecThis`): `=> t.A` for `a`
    /// of `t: T` with `T <: AnyRef { type A; def a: A }`.
    pub fn term_refinement_of(&mut self, prefix: TypeId, t: TypeId, name: NameId) -> Option<TypeId> {
        self.term_refinement_in(t, name, (prefix, Vec::new()))
    }

    /// The info a refinement of `t`, a part of `prefix`'s widened type inside recursive types
    /// `recs`, gives term member `name`; of both sides of an intersection, their infos
    /// intersected, a by-name one widened if the other is not, unless one is a method's (dotty's
    /// `infoMeet`).
    fn term_refinement_in(
        &mut self,
        mut t: TypeId,
        name: NameId,
        (prefix, mut recs): (TypeId, Vec<Binder>),
    ) -> Option<TypeId> {
        for _ in 0..MAX_STEPS {
            match *self.ty(t) {
                Type::Refined(_, n, info)
                    if n == name && !matches!(self.ty(info), Type::Alias(_) | Type::Bounds(..)) =>
                {
                    return Some(self.rec_this_replaced(info, &recs, prefix));
                }
                Type::Rec(b, p) => {
                    recs.push(b);
                    t = p;
                }
                Type::Refined(p, ..) | Type::Annotated(p, _) | Type::Flexible(p) => t = p,
                Type::And(a, b) => {
                    let a = self.term_refinement_in(a, name, (prefix, recs.clone()));
                    let b = self.term_refinement_in(b, name, (prefix, recs));
                    let (Some(a), Some(b)) = (a, b) else { return a.or(b) };
                    let method =
                        |u: &Self, x: TypeId| matches!(u.ty(x), Type::Method { .. } | Type::Poly { .. });
                    return match (*self.ty(a), *self.ty(b)) {
                        _ if a == b => Some(a),
                        _ if method(self, a) || method(self, b) => None,
                        (Type::ByName(_), Type::ByName(_)) => Some(self.glb(a, b)),
                        (Type::ByName(x), _) => Some(self.glb(x, b)),
                        (_, Type::ByName(y)) => Some(self.glb(a, y)),
                        _ => Some(self.glb(a, b)),
                    };
                }
                _ => match self.dealias(t) {
                    d if d != t => t = d,
                    _ => return None,
                },
            }
        }
        None
    }
}
