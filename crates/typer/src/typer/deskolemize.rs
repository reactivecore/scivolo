// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Types without skolems (dotty's `deskolemized`, an approximating type map): a skolem by its
//! type where it occurs covariantly, `Nothing & ` its type where contravariantly, by bounds where
//! invariantly.

use tasty::{Kind, NOTHING, Type, TypeId, TypeList, Universe};

/// `t` approximated without skolems at variance `v`, a type lambda alias applied to a wildcard
/// covariantly reduced as `Universe::wildcard_applied` does; `None` where the approximation needs
/// more than the subset.
pub fn deskolemized(u: &mut Universe, t: TypeId, v: i8) -> Option<TypeId> {
    if !has_skolem(u, t) {
        return Some(t);
    }
    Some(match *u.ty(t) {
        Type::Skolem(_, info) => {
            let hi = deskolemized(u, info, 1)?;
            range(u, NOTHING, hi, v)
        }
        Type::Sym(Some(p), s) if u.symbol(s).kind == Kind::Class && is_skolem(u, p) => {
            let Type::Skolem(_, info) = *u.ty(p) else { return None };
            let hi = deskolemized(u, info, 1)?;
            let hi = u.intern_type(Type::Sym(Some(hi), s));
            range(u, NOTHING, hi, v)
        }
        Type::Sym(Some(p), s) if u.symbol(s).kind == Kind::Type && is_skolem(u, p) => {
            let Type::Skolem(_, info) = *u.ty(p) else { return None };
            let info = deskolemized(u, info, 1)?;
            let member = match u.refinement_info(info, s) {
                Some(refined) => refined,
                None => u.member_info(info, s),
            };
            let bounds = match *u.ty(member) {
                Type::Bounds(lo, hi) => (lo, hi),
                Type::Alias(a) => return deskolemized(u, a, v),
                _ => return None,
            };
            match v {
                1 => u.intern_type(Type::Sym(Some(info), s)),
                _ => range(u, bounds.0, bounds.1, v),
            }
        }
        Type::Sym(Some(p), s) if u.symbol(s).kind == Kind::TypeParam && is_skolem(u, p) => {
            let Type::Skolem(_, info) = *u.ty(p) else { return None };
            let info = deskolemized(u, info, 1)?;
            let arg = u.arg_for_param(info, s)?;
            let Some((lo, hi)) = u.bounds(arg) else { return deskolemized(u, arg, v) };
            match v {
                1 => hi,
                -1 => lo,
                _ => arg,
            }
        }
        Type::Sym(Some(p), s) if v == 1 => {
            let p = deskolemized(u, p, 1)?;
            match u.refinement_info(p, s).and_then(|i| u.type_alias(i)) {
                Some(a) => a,
                None => {
                    let s = u.member_on_prefix(p, s);
                    u.intern_type(Type::Sym(Some(p), s))
                }
            }
        }
        Type::TypeRef(p, name) if v == 1 => {
            let p = deskolemized(u, p, 1)?;
            match u.refinement_named(p, name).and_then(|i| u.type_alias(i)) {
                Some(a) => a,
                None => u.intern_type(Type::TypeRef(p, name)),
            }
        }
        Type::TermRef(p, name) if v == 1 => {
            let p = deskolemized(u, p, 1)?;
            u.intern_type(Type::TermRef(p, name))
        }
        Type::Applied(..) if v == 0 => match class_applied_range(u, t).or_else(|| invariant_range(u, t))? {
            (lo, hi) if lo == hi => lo,
            (lo, hi) => u.intern_type(Type::Bounds(lo, hi)),
        },
        _ if v == 0 => return None,
        Type::Applied(tycon, args) => return applied_deskolemized(u, tycon, args, v),
        Type::Refined(parent, name, info) if v == 1 => {
            let parent = deskolemized(u, parent, 1)?;
            let kind = *u.ty(info);
            let info = match kind {
                _ if !has_skolem(u, info) => info,
                Type::Alias(a) => match invariant_range(u, a)? {
                    (lo, hi) if lo == hi => u.intern_type(Type::Alias(lo)),
                    (lo, hi) => u.intern_type(Type::Bounds(lo, hi)),
                },
                Type::Bounds(lo, hi) => {
                    let (lo, hi) = (deskolemized(u, lo, -1)?, deskolemized(u, hi, 1)?);
                    u.intern_type(Type::Bounds(lo, hi))
                }
                _ => return None,
            };
            u.intern_type(Type::Refined(parent, name, info))
        }
        Type::And(a, b) => {
            let (a, b) = (deskolemized(u, a, v)?, deskolemized(u, b, v)?);
            u.intern_type(Type::And(a, b))
        }
        Type::Or(a, b, soft) => {
            let (a, b) = (deskolemized(u, a, v)?, deskolemized(u, b, v)?);
            u.intern_type(Type::Or(a, b, soft))
        }
        Type::Bounds(lo, hi) => {
            let (lo, hi) = (deskolemized(u, lo, -v)?, deskolemized(u, hi, v)?);
            u.intern_type(Type::Bounds(lo, hi))
        }
        Type::Flexible(a) => {
            let a = deskolemized(u, a, v)?;
            u.flexible(a)
        }
        _ => return None,
    })
}

/// The range from `lo` to `hi` at variance `v` (dotty's `ApproximatingTypeMap.range`): `hi`
/// covariantly, `lo` contravariantly, `Nothing & hi` for a `lo` of `Nothing`, bounds invariantly.
fn range(u: &mut Universe, lo: TypeId, hi: TypeId, v: i8) -> TypeId {
    match v {
        1 => hi,
        -1 if lo == NOTHING => u.intern_type(Type::And(NOTHING, hi)),
        -1 => lo,
        _ => u.intern_type(Type::Bounds(lo, hi)),
    }
}

/// `tycon[args]` without skolems at variance `v`, not 0: its arguments approximated at the
/// variances of its parameters, a wildcard's bounds at `v` (`Class[? <: x.CAP]`
/// of `Class.asSubclass`); a type lambda alias given a wildcard at `v` 1 reduced as
/// `Universe::wildcard_applied` does (dotty's `derivedAppliedType`, whose `appliedTo` reduces it);
/// at `v` -1, where an invariant parameter's argument needs bounds, `Nothing & Any` for a type
/// lambda and `Nothing & C[? …]` for a class (dotty's `range` of `Nothing` and those).
fn applied_deskolemized(u: &mut Universe, tycon: TypeId, args: TypeList, v: i8) -> Option<TypeId> {
    let tycon = match has_skolem(u, tycon) {
        true if v == 1 => deskolemized(u, tycon, 1)?,
        true => return None,
        false => tycon,
    };
    let n = u.types_of(args).len();
    let own = u.sym_of(tycon).map(|s| u.variances(s)).filter(|v| v.len() == n);
    let variances = match own {
        Some(v) => v,
        None => {
            let class = u.class_symbol(tycon)?;
            u.variances(class)
        }
    };
    let mut mapped = Vec::new();
    let mut ranged = false;
    for i in 0..n {
        let a = u.types_of(args)[i];
        let at = u.arg_variance(a, variances.get(i).copied().unwrap_or(0), v);
        let m = deskolemized(u, a, at)?;
        ranged |= u.bounds(a).is_none() && matches!(u.ty(m), Type::Bounds(..));
        mapped.push(m);
    }

    let lambda = u.dealias(tycon);
    let is_lambda = u.lambda(lambda).is_some();
    if ranged && v == -1 {
        let hi = match is_lambda {
            true => tasty::ANY,
            false => u.intern_applied(tycon, &mapped),
        };
        return Some(u.intern_type(Type::And(NOTHING, hi)));
    }
    let wild = mapped.iter().any(|&a| matches!(u.ty(a), Type::Bounds(..)));
    if wild
        && v == 1
        && is_lambda
        && let Some(reduced) = u.wildcard_applied(lambda, &mapped)
    {
        return Some(reduced);
    }
    Some(u.intern_applied(tycon, &mapped))
}

/// The lower and upper approximations of `t` without skolems at an invariant position, equal where
/// it needs none: a type constructor other than a class applied to arguments that need one is
/// approximated by its applications to their lower and to their upper approximations, swapped
/// for a contravariant parameter, where each such argument's parameter is variant, else by
/// `Nothing` and `Any` (dotty's `derivedAppliedType` with `distributeArgs`, for `isLambdaSub`);
/// `None` where that needs more than the subset.
fn invariant_range(u: &mut Universe, t: TypeId) -> Option<(TypeId, TypeId)> {
    if !has_skolem(u, t) {
        return Some((t, t));
    }
    if let Type::Applied(tycon, args) = *u.ty(t) {
        if has_skolem(u, tycon) || u.class_symbol(tycon).is_some_and(|c| u.is_class(c)) {
            return None;
        }
        let n = u.types_of(args).len();
        let variances = u.tycon_variances(tycon, n);
        let (mut los, mut his) = (Vec::new(), Vec::new());
        for (i, &variance) in variances.iter().enumerate() {
            let (lo, hi) = invariant_range(u, u.types_of(args)[i])?;
            let (lo, hi) = match variance {
                _ if lo == hi => (lo, hi),
                1 => (lo, hi),
                -1 => (hi, lo),
                _ => return Some((NOTHING, tasty::ANY)),
            };
            los.push(lo);
            his.push(hi);
        }
        return Some((u.intern_applied(tycon, &los), u.intern_applied(tycon, &his)));
    }
    if matches!(u.ty(t), Type::Bounds(..)) {
        return None;
    }
    let mapped = deskolemized(u, t, 0)?;
    match *u.ty(mapped) {
        Type::Bounds(lo, hi) => Some((lo, hi)),
        _ => Some((mapped, mapped)),
    }
}

/// The lower and upper approximations of `t`, a class applied to arguments, without skolems at an
/// invariant position: the class applied to its arguments' lower and to their upper
/// approximations, swapped for a contravariant parameter; where an invariant parameter's argument
/// needs one, `Nothing` and the class applied to each such argument's approximations as bounds
/// (dotty's `ApproximatingTypeMap.derivedAppliedType`); `None` where that needs more than the
/// subset.
fn class_applied_range(u: &mut Universe, t: TypeId) -> Option<(TypeId, TypeId)> {
    let Type::Applied(tycon, args) = *u.ty(t) else { return None };
    let class = u.class_symbol(tycon).filter(|&c| u.is_class(c) && !has_skolem(u, tycon))?;
    let args = u.types_of(args).to_vec();
    let variances = u.variances(class);
    if variances.len() != args.len() {
        return None;
    }
    let mut ranges = Vec::new();
    for &a in &args {
        let m = deskolemized(u, a, 0)?;
        ranges.push(match *u.ty(m) {
            Type::Bounds(lo, hi) if m != a => (lo, hi),
            _ => (m, m),
        });
    }
    let distributed = ranges.iter().zip(&variances).all(|(&(lo, hi), &v)| lo == hi || v != 0);
    if !distributed {
        let his: Vec<TypeId> = ranges
            .iter()
            .map(|&(lo, hi)| if lo == hi { lo } else { u.intern_type(Type::Bounds(lo, hi)) })
            .collect();
        return Some((NOTHING, u.intern_applied(tycon, &his)));
    }
    let (los, his): (Vec<TypeId>, Vec<TypeId>) =
        ranges.iter().zip(&variances).map(|(&(lo, hi), &v)| if v < 0 { (hi, lo) } else { (lo, hi) }).unzip();
    Some((u.intern_applied(tycon, &los), u.intern_applied(tycon, &his)))
}

/// `t` with each skolem replaced by its type (as dotty's `TreePickler` writes it); `None` unless
/// that is also `t` approximated covariantly.
pub fn skolems_widened(u: &mut Universe, t: TypeId) -> Option<TypeId> {
    let widened = u.map_type(t, &mut |u, x| match *u.ty(x) {
        Type::Skolem(_, info) => Some(info),
        _ => None,
    });
    (deskolemized(u, t, 1)? == widened).then_some(widened)
}

/// Whether `t` has a skolem in it.
pub fn has_skolem(u: &Universe, t: TypeId) -> bool {
    u.any_part(t, &mut |u, part| is_skolem(u, part))
}

fn is_skolem(u: &Universe, t: TypeId) -> bool {
    matches!(u.ty(t), Type::Skolem(..))
}
