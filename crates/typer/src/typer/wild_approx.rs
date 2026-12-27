// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Expected types with their open type variables approximated by wildcards (dotty's
//! `wildApprox`), as transparent inline methods constrain their results.

use super::Typer;
use super::type_ops::TypeOps;
use crate::constraint::Constraint;
use syntax::config::SourceVersion;
use tasty::tags::INLINE;
use tasty::{ANY, NOTHING, SymbolId, Type, TypeId, TypeVars, Universe, VarId};

impl Typer<'_> {
    /// The type that constrains `result`, the result of method `meth`: `pt`, approximated by
    /// wildcards if `meth` is a transparent inline method, an inline method returning a match
    /// alias, or any inline method below Scala 3.4, unless the code being typed is in an inline
    /// method (dotty's `constrainResult(meth, mt, pt)`, `Inlines.isInlineable`).
    pub fn result_pt(&mut self, meth: Option<SymbolId>, result: TypeId, pt: TypeId) -> TypeId {
        let Some(m) = meth else { return pt };
        if self.u.comparison_owner().is_some_and(|o| self.enclosing_inline(o).is_some()) {
            return pt;
        }
        let approximated = self.is_transparent_inline(m)
            || self.u.symbol(m).flags.has(INLINE)
                && (!self.source_version.is_at_least(SourceVersion::V3_4)
                    || self.u.underlying_match(result).is_some());
        if approximated { self.types().wild_approx(pt) } else { pt }
    }
}

impl TypeOps<'_> {
    /// `t` with its uninstantiated type variables replaced by wildcards of their bounds, those
    /// approximated in turn; a variable within its own bounds by an unbounded wildcard. A type `F[A]`
    /// of a variable `F` becomes a wildcard of the bounds of `F` applied to `A`, `A & B` or `A | B` with
    /// a wildcard side one of the intersected or united bounds, and a type variable of a pattern one of
    /// its bounds.
    pub fn wild_approx(&mut self, t: TypeId) -> TypeId {
        let t = self.zonk(t);
        approx(self.u, self.constraint, t, &mut Vec::new())
    }

    /// `t` with its uninstantiated type variables, taken to conform to and from every type, replaced
    /// by unbounded wildcards, but for `F` in `F[A]`, which fits only an applied type (dotty's
    /// comparisons under `Mode.TypevarsMissContext`).
    pub fn vars_assumed(&mut self, t: TypeId) -> TypeId {
        let t = self.zonk(t);
        assume(self.u, t)
    }
}

fn assume(u: &mut Universe, t: TypeId) -> TypeId {
    u.map_type(t, &mut |u, part| {
        if let Some((tycon, args)) = u.applied(part)
            && u.var(tycon).is_some()
        {
            let mut args = args.to_vec();
            args.iter_mut().for_each(|a| *a = assume(u, *a));
            return Some(u.intern_applied(tycon, &args));
        }
        u.var(part).map(|_| u.intern_type(Type::Wildcard(None)))
    })
}

fn approx(u: &mut Universe, constraint: &Constraint, t: TypeId, seen: &mut Vec<VarId>) -> TypeId {
    u.map_type(t, &mut |u, part| {
        if let Some((tycon, args)) = u.applied(part).map(|(c, args)| (c, args.to_vec()))
            && (u.var(tycon).is_some() || pattern_bounds(u, tycon).is_some())
        {
            return Some(approx_applied(u, constraint, (tycon, &args), seen));
        }
        if let Type::And(a, b) = *u.ty(part) {
            let (a, b) = (approx(u, constraint, a, seen), approx(u, constraint, b, seen));
            return Some(approx_and(u, a, b));
        }
        if let Type::Or(a, b, soft) = *u.ty(part) {
            let (a, b) = (approx(u, constraint, a, seen), approx(u, constraint, b, seen));
            return Some(approx_or(u, a, b, soft));
        }
        if let Some(bounds) = pattern_bounds(u, part) {
            return Some(u.intern_type(Type::Wildcard(Some(bounds))));
        }
        let v = u.var(part)?;
        if let Some(inst) = constraint.instance(v) {
            return Some(approx(u, constraint, inst, seen));
        }
        if seen.contains(&v) {
            return Some(u.intern_type(Type::Wildcard(None)));
        }
        seen.push(v);
        let (lo, hi) = constraint.bounds(v);
        let (lo, hi) = (approx(u, constraint, lo, seen), approx(u, constraint, hi, seen));
        seen.pop();
        let bounds = u.intern_type(Type::Bounds(lo, hi));
        Some(u.intern_type(Type::Wildcard(Some(bounds))))
    })
}

/// Approximates the application of type variable `tycon` to `args` (dotty's `wildApprox` of an
/// `AppliedType`): by an unbounded wildcard if the upper bound of `tycon` takes other parameters.
fn approx_applied(
    u: &mut Universe,
    constraint: &Constraint,
    (tycon, args): (TypeId, &[TypeId]),
    seen: &mut Vec<VarId>,
) -> TypeId {
    let tycon = approx(u, constraint, tycon, seen);
    let args: Vec<TypeId> = args.iter().map(|&a| approx(u, constraint, a, seen)).collect();
    let Type::Wildcard(bounds) = *u.ty(tycon) else {
        let applied = u.intern_applied(tycon, &args);
        return u.beta_reduced(applied);
    };

    let takes_args = |u: &Universe, t: TypeId| u.lambda(t).is_some_and(|l| l.names().len() == args.len());
    let Some((lo, hi)) = bounds.and_then(|b| u.bounds(b)).filter(|&(_, hi)| takes_args(u, hi)) else {
        return u.intern_type(Type::Wildcard(None));
    };
    let mut bound = |t: TypeId| match takes_args(u, t) {
        true => {
            let applied = u.intern_applied(t, &args);
            u.beta_reduced(applied)
        }
        false => t,
    };
    let (lo, hi) = (bound(lo), bound(hi));
    wildcard_within(u, lo, hi)
}

/// Determines the bounds of the type variable `t` of a pattern, as of `t` in `case x: List[t]`.
fn pattern_bounds(u: &mut Universe, t: TypeId) -> Option<TypeId> {
    let (None, s) = u.sym_ref(t)? else { return None };
    if !u.is_pattern_bound(s) {
        return None;
    }
    let info = u.info(s);
    u.bounds(info).map(|_| info)
}

/// Intersects the approximated types `a` and `b` (dotty's `approxAnd`): with a wildcard among them
/// by a wildcard, a side that is none taken as an upper bound.
fn approx_and(u: &mut Universe, a: TypeId, b: TypeId) -> TypeId {
    let (wild_a, wild_b) = (wild_bounds(u, a), wild_bounds(u, b));
    if wild_a.is_none() && wild_b.is_none() {
        return if a == b { a } else { u.intern_type(Type::And(a, b)) };
    }
    let (lo_a, hi_a) = wild_a.unwrap_or((NOTHING, a));
    let (lo_b, hi_b) = wild_b.unwrap_or((NOTHING, b));
    let (lo, hi) = (both(u, lo_a, lo_b), both(u, hi_a, hi_b));
    wildcard_within(u, lo, hi)
}

/// Unites the approximated types `a` and `b`, softly if `soft` (dotty's `approxOr`): with a wildcard
/// among them by a wildcard within the union of their bounds, so above what both have as a lower
/// bound.
fn approx_or(u: &mut Universe, a: TypeId, b: TypeId, soft: bool) -> TypeId {
    let (wild_a, wild_b) = (wild_bounds(u, a), wild_bounds(u, b));
    if wild_a.is_none() && wild_b.is_none() {
        return u.intern_type(Type::Or(a, b, soft));
    }
    let (lo_a, hi_a) = wild_a.unwrap_or((a, a));
    let (lo_b, hi_b) = wild_b.unwrap_or((b, b));
    let lo = both(u, lo_a, lo_b);
    let hi = match () {
        () if hi_a == ANY || hi_b == ANY => ANY,
        () if hi_a == hi_b || hi_b == NOTHING => hi_a,
        () if hi_a == NOTHING => hi_b,
        () => u.intern_type(Type::Or(hi_a, hi_b, soft)),
    };
    wildcard_within(u, lo, hi)
}

/// Reads the bounds of `t` if it is a wildcard.
fn wild_bounds(u: &Universe, t: TypeId) -> Option<(TypeId, TypeId)> {
    let Type::Wildcard(bounds) = *u.ty(t) else { return None };
    Some(bounds.and_then(|b| u.bounds(b)).unwrap_or((NOTHING, ANY)))
}

fn wildcard_within(u: &mut Universe, lo: TypeId, hi: TypeId) -> TypeId {
    let bounds = u.intern_type(Type::Bounds(lo, hi));
    u.intern_type(Type::Wildcard(Some(bounds)))
}

/// Intersects bounds `a` and `b`.
fn both(u: &mut Universe, a: TypeId, b: TypeId) -> TypeId {
    match () {
        () if a == NOTHING || b == NOTHING => NOTHING,
        () if a == b || b == ANY => a,
        () if a == ANY => b,
        () => u.intern_type(Type::And(a, b)),
    }
}
