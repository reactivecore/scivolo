// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala

use super::Approx;
use crate::types::TypeList;
use crate::{ANY, NOTHING, Type, TypeId, Universe};

/// Maps a part of a type at a variance.
pub type PartMap<'a> = dyn FnMut(&mut Universe, TypeId, i8) -> Approx + 'a;

/// Rebuilds `t`, at variance `v`, from its parts mapped by `m` at theirs (those of
/// `Universe::fold_over`), a range at an invariant place where a part mapped to a range (dotty's
/// `mapOver` of an `ApproximatingTypeMap`): `List[p.T]` with `p.T` mapped to `Nothing .. Int` gives
/// `List[Int]` covariantly, `Array[p.T]` gives `Array[? <: Int]`. A selection on a range prefix is
/// what the member is known to stand for, an intersection or union of ranges their glb or lub, a
/// type constructor that became a type lambda is applied, one that became `Nothing` or `Any` stays
/// alone; a skolem whose type changed is the range up to that type. `m` walks on into the part by
/// calling `map_over`, and maps the types it has its own rules for itself.
pub fn map_over(u: &mut Universe, t: TypeId, v: i8, m: &mut PartMap<'_>) -> Approx {
    match *u.ty(t) {
        Type::Sym(Some(p), _) | Type::TypeRef(p, _) | Type::TermRef(p, _) => {
            let pre = m(u, p, v.max(0));
            super::derived_select(u, t, p, pre, v, m)
        }
        Type::Applied(tycon, args) => applied(u, t, tycon, args, v, m),
        Type::Alias(x) => {
            let x = m(u, x, 0);
            super::alias(u, x, v)
        }
        Type::Bounds(lo, hi) => {
            let (lo, hi) = (m(u, lo, -v), m(u, hi, v));
            super::bounds(u, lo, hi, v)
        }
        Type::Refined(parent, name, info) => {
            let (parent, info) = (m(u, parent, v), m(u, info, v));
            super::refined(u, parent, name, info, v)
        }
        Type::And(a, b) => {
            let parts = [m(u, a, v), m(u, b, v)];
            let ranged = parts.iter().any(|p| p.is_range());
            super::derived(u, &parts, &[], v, &mut |u, p| match ranged {
                true => u.glb(p[0], p[1]),
                false if p[0] == p[1] => p[0],
                false => u.intern_type(Type::And(p[0], p[1])),
            })
        }
        Type::Or(a, b, soft) => {
            let parts = [m(u, a, v), m(u, b, v)];
            let ranged = parts.iter().any(|p| p.is_range());
            super::derived(u, &parts, &[], v, &mut |u, p| match ranged {
                true => u.lub_as(p[0], p[1], soft),
                false if p[0] == p[1] => p[0],
                false => u.intern_type(Type::Or(p[0], p[1], soft)),
            })
        }
        Type::Annotated(x, _) => {
            let x = m(u, x, v);
            let parts = u.mapped_annotation_parts(t);
            let parts: Vec<_> = parts.into_iter().map(|r| m(u, r, v)).collect();
            u.approx_annotation(t, x, &parts, v)
        }
        Type::ByName(x) => unary(u, x, v, m, Type::ByName),
        Type::Rec(b, x) => unary(u, x, v, m, |x| Type::Rec(b, x)),
        Type::Flexible(x) => {
            let x = m(u, x, v);
            flexible(u, x, v)
        }
        Type::Method { params, result, .. }
        | Type::Poly { params, result, .. }
        | Type::Lambda { params, result, .. } => {
            let pv = if matches!(u.ty(result), Type::MatchCase(..)) { 0 } else { -v };
            let params = u.params_of(params).to_vec();
            let params: Vec<_> = params.iter().map(|&(_, p)| m(u, p, pv)).collect();
            let result = m(u, result, v);
            super::lambda(u, t, &params, result, v)
        }
        Type::Super(this, parent) => match [m(u, this, v), m(u, parent, v)] {
            [Approx::Exact(this), Approx::Exact(parent)] => {
                Approx::Exact(u.intern_type(Type::Super(this, parent)))
            }
            _ => super::empty(u, v),
        },
        Type::Match { bound, scrutinee, cases } => super::match_types::map(u, bound, scrutinee, cases, v, m),
        Type::MatchCase(pat, body) => {
            let parts = [m(u, pat, 0), m(u, body, v)];
            super::derived(u, &parts, &[], v, &mut |u, p| u.intern_type(Type::MatchCase(p[0], p[1])))
        }
        Type::Skolem(_, info) => match m(u, info, v) {
            Approx::Exact(i) if i == info => Approx::Exact(t),
            i => super::range(u, Approx::Exact(NOTHING), i, v),
        },
        Type::Wildcard(Some(b)) => {
            let b = m(u, b, v).to_bounds(u);
            Approx::Exact(u.intern_type(Type::Wildcard(Some(b))))
        }
        _ => Approx::Exact(t),
    }
}

/// Rebuilds a flexible type from its underlying type approximated as `x`: flexible again if
/// exact and not `Nothing`, the range `lo | Null .. hi` if a range (dotty's `derivedFlexibleType`).
pub fn flexible(u: &mut Universe, x: Approx, v: i8) -> Approx {
    match x {
        Approx::Exact(NOTHING) => x,
        Approx::Exact(x) => Approx::Exact(u.flexible(x)),
        Approx::Range(lo, hi) => {
            let lo = u.or_null(lo);
            super::range(u, Approx::Exact(lo), Approx::Exact(hi), v)
        }
    }
}

fn unary(u: &mut Universe, x: TypeId, v: i8, m: &mut PartMap<'_>, make: impl Fn(TypeId) -> Type) -> Approx {
    let x = m(u, x, v);
    super::derived(u, &[x], &[], v, &mut |u, p| u.intern_type(make(p[0])))
}

/// `t`, which is `tycon[args]`, mapped; a constructor that became a type lambda is applied, one
/// that became `Nothing` or `Any` stays alone. An alias of a class constructor, as
/// `type Al[A, B] = Bx[A, B]`, is that class where an argument is approximated: `Al[K, X]` of
/// TASTy, which dotty reads as `Bx[K, X]`, becomes `Bx[?, X]`.
fn applied(u: &mut Universe, t: TypeId, tycon: TypeId, args: TypeList, v: i8, m: &mut PartMap<'_>) -> Approx {
    let c = m(u, tycon, v);
    let args = u.types_of(args).to_vec();
    let variances = u.tycon_variances(tycon, args.len());
    let mut mapped = Vec::with_capacity(args.len());
    for (&arg, &pv) in args.iter().zip(&variances) {
        let av = u.arg_variance(arg, pv, v);
        mapped.push(m(u, arg, av));
    }
    if mapped.iter().any(|a| a.is_range())
        && let Some(lambda) = u.eta_alias(tycon, &args)
    {
        let on_class = u.intern_applied(lambda, &args);
        let on_class = u.beta_reduced(on_class);
        return map_over(u, on_class, v, m);
    }
    let applied = super::applied(u, c, &mapped, &variances, v);
    if c == Approx::Exact(tycon) {
        return applied;
    }
    match applied {
        Approx::Exact(x) if x == t => applied,
        Approx::Exact(x) => Approx::Exact(reduced_application(u, x)),
        Approx::Range(lo, hi) => {
            let (lo, hi) = (reduced_application(u, lo), reduced_application(u, hi));
            super::range(u, Approx::Exact(lo), Approx::Exact(hi), v)
        }
    }
}

/// Reduces application `t`: `Nothing` or `Any` applied stays alone, `(A & B)[C]` is
/// `A[C] & B[C]`, a type lambda's is beta-reduced (dotty's `appliedTo`).
fn reduced_application(u: &mut Universe, t: TypeId) -> TypeId {
    let Some((tycon, args)) = u.applied(t).map(|(tycon, args)| (tycon, args.to_vec())) else { return t };
    if tycon == NOTHING || tycon == ANY {
        return tycon;
    }
    if let Type::And(a, b) = *u.ty(tycon) {
        let [a, b] = [a, b].map(|side| {
            let applied = u.intern_applied(side, &args);
            reduced_application(u, applied)
        });
        return u.intern_type(Type::And(a, b));
    }
    if u.lambda(tycon).is_some() { u.beta_reduced(t) } else { t }
}
