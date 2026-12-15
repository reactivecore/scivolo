// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Approximations of mapped types by ranges (dotty's `ApproximatingTypeMap`).

mod map;
mod match_types;
mod select;

use crate::{ANY, NOTHING, NameId, Type, TypeId, Universe};
pub use map::{PartMap, flexible, map_over};
pub use match_types::derived as derived_match;
pub use select::{arg, derived_select};

/// A mapped type, or the range of types between a lower and an upper bound.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Approx {
    Exact(TypeId),
    Range(TypeId, TypeId),
}

impl Approx {
    pub fn lo(self) -> TypeId {
        match self {
            Approx::Exact(t) | Approx::Range(t, _) => t,
        }
    }

    pub fn hi(self) -> TypeId {
        match self {
            Approx::Exact(t) | Approx::Range(_, t) => t,
        }
    }

    pub fn is_range(self) -> bool {
        matches!(self, Approx::Range(..))
    }

    /// The bounds of a range as a wildcard argument (dotty's `rangeToBounds`).
    pub fn to_bounds(self, u: &mut Universe) -> TypeId {
        match self {
            Approx::Exact(t) => t,
            Approx::Range(lo, hi) => {
                let lo = u.bounds(lo).map_or(lo, |(l, _)| l);
                let hi = u.bounds(hi).map_or(hi, |(_, h)| h);
                u.intern_type(Type::Bounds(lo, hi))
            }
        }
    }
}

/// The types between `lo` and `hi` at variance `v`: the bound `v` chooses, `Nothing & hi` for the
/// lower bound `Nothing`, or the range.
pub fn range(u: &mut Universe, lo: Approx, hi: Approx, v: i8) -> Approx {
    let (lo, hi) = (lo.lo(), hi.hi());
    if v > 0 {
        Approx::Exact(hi)
    } else if v < 0 && lo == NOTHING {
        Approx::Exact(nothing_and(u, hi))
    } else if v < 0 || lo == hi {
        Approx::Exact(lo)
    } else {
        Approx::Range(lo, hi)
    }
}

/// Builds `Nothing & hi`, for a type constructor `hi` under its parameters, as
/// `[X] =>> Nothing & List[X]` for `List`.
fn nothing_and(u: &mut Universe, hi: TypeId) -> TypeId {
    let expanded = u.eta_expanded(hi);
    match *u.ty(expanded) {
        Type::Lambda { binder, params, result } => {
            let result = u.intern_type(Type::And(NOTHING, result));
            u.intern_type(Type::Lambda { binder, params, result })
        }
        _ => u.intern_type(Type::And(NOTHING, hi)),
    }
}

/// `Nothing .. Any` at variance `v` (dotty's `emptyRange`).
pub fn empty(u: &mut Universe, v: i8) -> Approx {
    range(u, Approx::Exact(NOTHING), Approx::Exact(ANY), v)
}

/// `make(parts)` for exact parts, the range of `make` over the lower and the upper parts
/// otherwise; `flip[i]` takes part `i`'s bounds the other way round.
pub fn derived(
    u: &mut Universe,
    parts: &[Approx],
    flip: &[bool],
    v: i8,
    make: &mut dyn FnMut(&mut Universe, &[TypeId]) -> TypeId,
) -> Approx {
    let pick = |upper: bool| -> Vec<TypeId> {
        let flipped = |i: usize| flip.get(i).copied().unwrap_or(false);
        parts.iter().enumerate().map(|(i, p)| if upper != flipped(i) { p.hi() } else { p.lo() }).collect()
    };
    if !parts.iter().any(|p| p.is_range()) {
        return Approx::Exact(make(u, &pick(true)));
    }
    let lo = make(u, &pick(false));
    let hi = make(u, &pick(true));
    range(u, Approx::Exact(lo), Approx::Exact(hi), v)
}

/// Rebuilds intersection or union `t` from its sides approximated as `parts`, the range of the
/// rebuilt lower and upper sides where one is a range.
pub fn and_or(u: &mut Universe, t: TypeId, parts: [Approx; 2], v: i8) -> Approx {
    let node = *u.ty(t);
    derived(u, &parts, &[], v, &mut |u, p| match node {
        Type::Or(_, _, soft) => u.intern_type(Type::Or(p[0], p[1], soft)),
        _ => u.intern_type(Type::And(p[0], p[1])),
    })
}

/// `tycon[args]` (dotty's `derivedAppliedType`): range arguments become wildcards at a
/// positive variance unless `tycon` is higher-kinded and neither a type lambda nor an alias of one
/// reduced with them (`Universe::wildcard_applied`), as `Lam[?]` of `type Lam[X] = Cell[List[X]]` to
/// `Cell[List[?]]`, are distributed over variant parameters otherwise, and give
/// `Nothing .. tycon[wildcards]` at an invariant one, `Nothing .. Any` if `tycon` is
/// higher-kinded, a type lambda or an alias of one, also of a match type.
pub fn applied(u: &mut Universe, tycon: Approx, args: &[Approx], variances: &[i8], v: i8) -> Approx {
    if let Approx::Range(lo, hi) = tycon {
        let lo = applied(u, Approx::Exact(lo), args, variances, v);
        let hi = applied(u, Approx::Exact(hi), args, variances, v);
        return range(u, lo, hi, v);
    }
    let tycon = tycon.hi();
    if !args.iter().any(|a| a.is_range()) {
        let args: Vec<_> = args.iter().map(|a| a.hi()).collect();
        return Approx::Exact(u.intern_applied(tycon, &args));
    }
    let wild_args: Vec<TypeId> = args.iter().map(|a| a.to_bounds(u)).collect();
    let lambda_sub = u.is_lambda_sub(tycon);
    let lambda = u.dealias(tycon);
    let reduces = u.lambda(lambda).is_some_and(|l| !matches!(u.ty(l.result), Type::Match { .. }));
    if v > 0 {
        if reduces && let Some(reduced) = u.wildcard_applied(lambda, &wild_args) {
            return Approx::Exact(reduced);
        }
        if !reduces && !lambda_sub {
            return Approx::Exact(u.intern_applied(tycon, &wild_args));
        }
    }
    let variance = |i: usize| variances.get(i).copied().unwrap_or(0);
    if args.iter().enumerate().all(|(i, a)| !a.is_range() || variance(i) != 0) {
        let flip: Vec<bool> = (0..args.len()).map(|i| variance(i) < 0).collect();
        return derived(u, args, &flip, v, &mut |u, args| u.intern_applied(tycon, args));
    }
    let hk = lambda_sub || u.lambda(lambda).is_some();
    let hi = match hk || args.iter().any(|&a| is_range_of_bounds(u, a)) {
        true => ANY,
        false => u.intern_applied(tycon, &wild_args),
    };
    range(u, Approx::Exact(NOTHING), Approx::Exact(hi), v)
}

/// Whether `a` is a range with bounds or an alias as one of its ends (dotty's
/// `isRangeOfNonTermTypes`).
fn is_range_of_bounds(u: &Universe, a: Approx) -> bool {
    let bounds = |t| matches!(u.ty(t), Type::Bounds(..) | Type::Alias(_) | Type::Wildcard(_));
    a.is_range() && (bounds(a.lo()) || bounds(a.hi()))
}

/// Type bounds `lo .. hi` (dotty's `derivedTypeBounds`).
pub fn bounds(u: &mut Universe, lo: Approx, hi: Approx, v: i8) -> Approx {
    if !lo.is_range() && !hi.is_range() {
        return Approx::Exact(u.intern_type(Type::Bounds(lo.hi(), hi.hi())));
    }
    let wide = u.intern_type(Type::Bounds(lo.lo(), hi.hi()));
    if v > 0 {
        return Approx::Exact(wide);
    }
    let narrow = u.intern_type(Type::Bounds(lo.hi(), hi.lo()));
    range(u, Approx::Exact(narrow), Approx::Exact(wide), v)
}

/// Method, polymorphic or lambda type `tpe` with parameter types `params` and result `result`
/// (dotty's `derivedLambdaType`); any other `tpe` as it is.
pub fn lambda(u: &mut Universe, tpe: TypeId, params: &[Approx], result: Approx, v: i8) -> Approx {
    let node = *u.ty(tpe);
    let (Type::Method { params: old, .. }
    | Type::Poly { params: old, .. }
    | Type::Lambda { params: old, .. }) = node
    else {
        return Approx::Exact(tpe);
    };
    let names: Vec<NameId> = u.params_of(old).iter().map(|&(n, _)| n).collect();
    let parts: Vec<Approx> = params.iter().copied().chain([result]).collect();
    let flip: Vec<bool> = (0..parts.len()).map(|i| i < params.len()).collect();
    derived(u, &parts, &flip, v, &mut |u, p| {
        let (ps, r) = p.split_at(names.len());
        let ps: Vec<_> = names.iter().zip(ps).map(|(&n, &t)| (n, t)).collect();
        let ps = u.intern_params(&ps);
        u.intern_type(match node {
            Type::Method { binder, implicit, contextual, .. } => {
                Type::Method { binder, params: ps, result: r[0], implicit, contextual }
            }
            Type::Poly { binder, .. } => Type::Poly { binder, params: ps, result: r[0] },
            Type::Lambda { binder, .. } => Type::Lambda { binder, params: ps, result: r[0] },
            other => other,
        })
    })
}

/// Type alias `= a` (dotty's `derivedAlias`).
pub fn alias(u: &mut Universe, a: Approx, v: i8) -> Approx {
    match a {
        Approx::Exact(a) => Approx::Exact(u.intern_type(Type::Alias(a))),
        Approx::Range(lo, hi) if v > 0 => Approx::Exact(u.intern_type(Type::Bounds(lo, hi))),
        Approx::Range(lo, hi) => {
            let (lo, hi) = (u.intern_type(Type::Alias(lo)), u.intern_type(Type::Alias(hi)));
            range(u, Approx::Exact(lo), Approx::Exact(hi), v)
        }
    }
}

/// `parent { name: info }` (dotty's `derivedRefinedType`).
pub fn refined(u: &mut Universe, parent: Approx, name: NameId, info: Approx, v: i8) -> Approx {
    if let Approx::Range(lo, hi) = parent {
        let lo = refined(u, Approx::Exact(lo), name, info, v);
        let hi = refined(u, Approx::Exact(hi), name, info, v);
        return range(u, lo, hi, v);
    }
    let parent = parent.hi();
    if parent == NOTHING {
        return Approx::Exact(parent);
    }
    let Approx::Range(lo, hi) = info else {
        return Approx::Exact(u.intern_type(Type::Refined(parent, name, info.hi())));
    };
    let is_alias = |u: &Universe, t| u.type_alias(t).is_some();
    let is_bounds = |u: &Universe, t| matches!(u.ty(t), Type::Alias(_) | Type::Bounds(..));
    if is_bounds(u, lo) && is_bounds(u, hi) && (is_alias(u, lo) || is_alias(u, hi)) {
        return range(u, Approx::Exact(NOTHING), Approx::Exact(parent), v);
    }
    let lo = u.intern_type(Type::Refined(parent, name, lo));
    let hi = u.intern_type(Type::Refined(parent, name, hi));
    range(u, Approx::Exact(lo), Approx::Exact(hi), v)
}
