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
    /// of a variable `F` becomes a wildcard of the bounds of `F` applied to `A`, and `A & B` with a
    /// wildcard side one of the intersected bounds.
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
        if let Some((tycon, args)) = u.applied(part)
            && u.var(tycon).is_some()
        {
            let args = args.to_vec();
            return Some(approx_applied(u, constraint, (tycon, &args), seen));
        }
        if let Type::And(a, b) = *u.ty(part) {
            let (a, b) = (approx(u, constraint, a, seen), approx(u, constraint, b, seen));
            return Some(approx_and(u, a, b));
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
    let bounds = u.intern_type(Type::Bounds(lo, hi));
    u.intern_type(Type::Wildcard(Some(bounds)))
}

/// Intersects the approximated types `a` and `b` (dotty's `approxAnd`): with a wildcard among them
/// by a wildcard, a side that is none taken as an upper bound.
fn approx_and(u: &mut Universe, a: TypeId, b: TypeId) -> TypeId {
    let bounds = |u: &Universe, t: TypeId| match *u.ty(t) {
        Type::Wildcard(bounds) => (true, bounds.and_then(|b| u.bounds(b)).unwrap_or((NOTHING, ANY))),
        _ => (false, (NOTHING, t)),
    };
    let ((wild_a, (lo_a, hi_a)), (wild_b, (lo_b, hi_b))) = (bounds(u, a), bounds(u, b));
    if a == b {
        return a;
    }
    if !wild_a && !wild_b {
        return u.intern_type(Type::And(a, b));
    }

    let mut both = |x: TypeId, y: TypeId| match () {
        () if x == NOTHING || y == NOTHING => NOTHING,
        () if x == y || y == ANY => x,
        () if x == ANY => y,
        () => u.intern_type(Type::And(x, y)),
    };
    let (lo, hi) = (both(lo_a, lo_b), both(hi_a, hi_b));
    let bounds = u.intern_type(Type::Bounds(lo, hi));
    u.intern_type(Type::Wildcard(Some(bounds)))
}
