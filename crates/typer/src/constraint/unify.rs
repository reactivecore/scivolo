// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//! Type variables that bound each other made one (dotty's `ConstraintHandling.unify`).

use super::Constraint;
use tasty::{ANY, NOTHING, Type, TypeId, TypeVars, Universe, VarId};

impl Constraint {
    /// For `v <: w` where `w <: v` holds already: one of the two instantiated to the other, which
    /// takes the bounds of both; `w` is kept unless `v` is nested less deeply. False and unchanged
    /// if `w <: v` does not hold, the joined bounds are unsatisfiable and narrower than each one's
    /// own (not so `A >: Int <: Singleton`, a block's local `x.type` avoided, with `B <: Singleton`),
    /// or the removed one's bounds cannot do without the local symbols defined after the kept one.
    pub fn unify(&mut self, u: &mut Universe, v: VarId, w: VarId) -> bool {
        let (ev, ew) = (self.vars[v.0 as usize], self.vars[w.0 as usize]);
        if v == w || ew.instance.is_some() {
            return false;
        }
        let Some(hi_w) = without_var(u, ew.hi, v) else { return false };
        let hi_v = without_var(u, ev.hi, w).unwrap_or(ev.hi);
        let ((kept, ek, hk), (removed, er, hr)) = if ev.at.nesting < ew.at.nesting {
            ((v, ev, hi_v), (w, ew, hi_w))
        } else {
            ((w, ew, hi_w), (v, ev, hi_v))
        };
        let Some(lo_r) = self.avoided(u, er.lo, ek.at, 1) else { return false };
        let Some(hr) = self.avoided(u, hr, ek.at, -1) else { return false };
        let (lo, hi) = both_bounds(u, (ek.lo, hk), (lo_r, hr));
        let held = [(ek.lo, hk), (lo_r, hr)].contains(&(lo, hi));
        let mark = self.mark();
        let kept_ref = u.intern_type(Type::Var(kept));
        self.instantiate(removed, kept_ref);
        let (lo, hi) = (self.without_self(u, lo, kept, true), self.without_self(u, hi, kept, false));
        self.set(kept, lo, hi);
        self.vars[kept.0 as usize].hard |= er.hard;
        let ok = hi == ANY || held || self.satisfiable(u, lo, hi);
        if !ok {
            self.rollback(mark);
        }
        ok
    }

    /// Instantiates `v` to `t`; a variable `t` without instance gets itself, also as `v`, dropped
    /// from its bounds, as `?0 <: ?1` for `?1 := ?0` (dotty's `replace`, which keeps each bound
    /// valid by `validBoundsFor`).
    pub fn replace(&mut self, u: &mut Universe, v: VarId, t: TypeId) {
        self.instantiate(v, t);
        let Some(w) = u.var(t).filter(|&w| w != v && self.instance(w).is_none()) else { return };
        let (lo, hi) = self.bounds(w);
        let (lo_w, hi_w) = (self.without_self(u, lo, w, true), self.without_self(u, hi, w, false));
        if (lo_w, hi_w) != (lo, hi) {
            self.set(w, lo_w, hi_w);
        }
    }

    /// `t`, a lower bound of `v` if `lower` else an upper one, without `v`, also as the instance
    /// of another variable, among the parts of its unions and intersections, as `?5 | Int` for
    /// `?5` (dotty's `validBoundFor`).
    pub fn without_self(&self, u: &mut Universe, t: TypeId, v: VarId, lower: bool) -> TypeId {
        let (a, b) = match *u.ty(t) {
            Type::Var(x) if x == v => return if lower { NOTHING } else { ANY },
            Type::Var(x) => {
                let Some(i) = self.vars[x.0 as usize].instance else { return t };
                let without = self.without_self(u, i, v, lower);
                return if without != i { without } else { t };
            }
            Type::Or(a, b, _) | Type::And(a, b) => (a, b),
            _ => return t,
        };
        let (x, y) = (self.without_self(u, a, v, lower), self.without_self(u, b, v, lower));
        match *u.ty(t) {
            _ if (x, y) == (a, b) => t,
            Type::Or(..) if x == NOTHING => y,
            Type::Or(..) if y == NOTHING => x,
            Type::Or(..) => u.lub(x, y),
            _ => meet(u, x, y),
        }
    }
}

/// `t` without the variable `v` among the parts of its top-level intersection, if `v` is one.
fn without_var(u: &mut Universe, t: TypeId, v: VarId) -> Option<TypeId> {
    match *u.ty(t) {
        Type::Var(x) if x == v => Some(ANY),
        Type::And(x, y) => match (without_var(u, x, v), without_var(u, y, v)) {
            (Some(x), _) => Some(meet(u, x, y)),
            (_, Some(y)) => Some(meet(u, x, y)),
            _ => None,
        },
        _ => None,
    }
}

impl Constraint {
    /// Gives `zonked`, the zonked upper bound `raw` of a variable, as the intersection of its
    /// parts, each dropped where another lies below it, an open variable by its upper bound, if
    /// a part of `raw`'s top-level intersection is a type variable (dotty's `fullUpperBound`,
    /// which joins the variables above it by `&`).
    pub fn met_upper(&self, u: &mut Universe, raw: TypeId, zonked: TypeId) -> TypeId {
        let mut raw_parts = Vec::new();
        and_parts(u, raw, &mut raw_parts);
        if !raw_parts.iter().any(|&p| u.var(p).is_some()) {
            return zonked;
        }
        let mut parts = Vec::new();
        and_parts(u, zonked, &mut parts);
        let mut kept: Vec<TypeId> = Vec::new();
        for (i, &p) in parts.iter().enumerate() {
            let dropped = parts.iter().enumerate().any(|(j, &q)| {
                j != i
                    && self.is_below(u, q, p, MAX_VAR_CHAIN)
                    && (j < i || !self.is_below(u, p, q, MAX_VAR_CHAIN))
            });
            if !dropped {
                kept.push(p);
            }
        }
        kept.into_iter().reduce(|a, b| u.glb(a, b)).unwrap_or(zonked)
    }

    /// Whether `a` lies below `b`, an open variable `a` where a part of its upper bound does.
    fn is_below(&self, u: &mut Universe, a: TypeId, b: TypeId, depth: u32) -> bool {
        if u.is_subtype(a, b) {
            return true;
        }
        let Some(v) = u.var(a).filter(|&v| self.instance(v).is_none() && depth > 0) else { return false };
        let mut parts = Vec::new();
        and_parts(u, self.bounds(v).1, &mut parts);
        parts.into_iter().any(|p| p != ANY && self.is_below(u, p, b, depth - 1))
    }
}

/// How many variables `is_below` follows through their upper bounds.
const MAX_VAR_CHAIN: u32 = 8;

fn and_parts(u: &Universe, t: TypeId, out: &mut Vec<TypeId>) {
    match *u.ty(t) {
        Type::And(a, b) => {
            and_parts(u, a, out);
            and_parts(u, b, out);
        }
        _ => out.push(t),
    }
}

/// Whether `t` has a type variable among its parts.
pub fn has_var(u: &mut Universe, t: TypeId) -> bool {
    let mut found = false;
    u.map_type(t, &mut |u, part| {
        found |= u.var(part).is_some();
        None
    });
    found
}

/// The bounds within both `k` and `r`: one of them if it lies within the other, `r` first, else
/// the union of the lower and the intersection of the upper bounds (dotty's `TypeBounds.&`).
fn both_bounds(u: &mut Universe, k: (TypeId, TypeId), r: (TypeId, TypeId)) -> (TypeId, TypeId) {
    let within = |u: &mut Universe, a: (TypeId, TypeId), b: (TypeId, TypeId)| {
        (b.0 == NOTHING || u.is_subtype(b.0, a.0)) && (b.1 == ANY || u.is_subtype(a.1, b.1))
    };
    if within(u, r, k) {
        r
    } else if within(u, k, r) {
        k
    } else {
        (join(u, k.0, r.0), first_meet(u, k.1, r.1))
    }
}

/// The union of `a` and `b`, `a` if each is below the other (dotty's `lub`).
fn join(u: &mut Universe, a: TypeId, b: TypeId) -> TypeId {
    if b == NOTHING || u.is_subtype(b, a) {
        a
    } else if a == NOTHING || u.is_subtype(a, b) {
        b
    } else {
        u.lub(a, b)
    }
}

/// The intersection of `a` and `b`, `a` if each is below the other (dotty's `glb`).
fn first_meet(u: &mut Universe, a: TypeId, b: TypeId) -> TypeId {
    if b == ANY || u.is_subtype(a, b) { a } else { meet(u, a, b) }
}

/// The intersection of `a` and `b`, one of them if it is below the other.
pub fn meet(u: &mut Universe, a: TypeId, b: TypeId) -> TypeId {
    if a == ANY || u.is_subtype(b, a) {
        b
    } else if b == ANY || u.is_subtype(a, b) {
        a
    } else {
        u.glb(a, b)
    }
}
