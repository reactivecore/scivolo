// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PickleQuotes.scala
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala

use super::class_bound::class_bound;
use tasty::{ANY, Kind, NOTHING, SymbolId, Type, TypeId, Universe};
use typer::approx::{self, Approx};

/// `t` with each abstract type that is not static, or reached through a value that is not,
/// approximated by its bounds as its variance asks, an alias through such a value its alias, a
/// member class of a class that is not static its parents, an intersection with `Any` where a
/// part changed its other part (dotty's `AvoidMap` of `getPicklableHoleType`).
pub fn avoided(u: &mut Universe, t: TypeId) -> TypeId {
    avoided_at(u, t, 1).hi()
}

fn avoided_at(u: &mut Universe, t: TypeId, v: i8) -> Approx {
    match *u.ty(t) {
        Type::And(a0, b0) => {
            let parts = [avoided_at(u, a0, v), avoided_at(u, b0, v)];
            if parts == [Approx::Exact(a0), Approx::Exact(b0)] {
                return Approx::Exact(t);
            }
            approx::derived(u, &parts, &[], v, &mut |u, p| match (p[0], p[1]) {
                (a, b) if is_any(u, a) => b,
                (a, b) if is_any(u, b) => a,
                (a, b) => u.intern_type(Type::And(a, b)),
            })
        }
        Type::Or(a, b, _) => {
            let parts = [avoided_at(u, a, v), avoided_at(u, b, v)];
            approx::and_or(u, t, parts, v)
        }
        Type::Applied(tycon, args) if u.lambda(tycon).is_none() => {
            let args = u.types_of(args).to_vec();
            avoided_applied(u, t, tycon, &args, v)
        }
        Type::Bounds(..) | Type::Alias(_) | Type::Annotated(..) | Type::Flexible(_) => {
            approx::map_over(u, t, v, &mut avoided_at)
        }
        Type::Refined(parent, name, info) => {
            let (p, i) = (avoided_at(u, parent, v), avoided_at(u, info, v));
            if (p, i) == (Approx::Exact(parent), Approx::Exact(info)) {
                return Approx::Exact(t);
            }
            approx::refined(u, p, name, i, v)
        }
        Type::Sym(..) | Type::TypeRef(..) => avoided_ref(u, t, v),
        Type::Method { params, result, .. }
        | Type::Poly { params, result, .. }
        | Type::Lambda { params, result, .. } => {
            let params: Vec<TypeId> = u.params_of(params).iter().map(|&(_, p)| p).collect();
            avoided_lambda(u, t, &params, result, v)
        }
        _ => Approx::Exact(children_avoided(u, t, v)),
    }
}

/// `tycon[args]` avoided at variance `v`, a member class `tycon` to avoid made its class bound
/// applied to `args`.
fn avoided_applied(u: &mut Universe, t: TypeId, tycon: TypeId, args: &[TypeId], v: i8) -> Approx {
    let variances = u.tycon_variances(tycon, args.len());
    let mapped: Vec<Approx> = args
        .iter()
        .zip(&variances)
        .map(|(&a, &pv)| {
            let av = u.arg_variance(a, pv, v);
            avoided_at(u, a, av)
        })
        .collect();
    if let Some(c) = avoided_class(u, tycon) {
        let args: Vec<TypeId> = mapped.iter().map(|a| a.to_bounds(u)).collect();
        let bound = class_bound(u, c, &args);
        let bound = avoided_at(u, bound, v);
        return approx::range(u, Approx::Exact(NOTHING), bound, v);
    }
    let c = avoided_at(u, tycon, v);
    if c == Approx::Exact(tycon) && mapped.iter().zip(args).all(|(m, &a)| *m == Approx::Exact(a)) {
        return Approx::Exact(t);
    }
    approx::applied(u, c, &mapped, &variances, v)
}

/// Method, polymorphic or lambda type `t` with its parameters avoided contravariantly and its
/// result covariantly (dotty's `derivedLambdaType`).
fn avoided_lambda(u: &mut Universe, t: TypeId, params: &[TypeId], result: TypeId, v: i8) -> Approx {
    let mapped: Vec<Approx> = params.iter().map(|&p| avoided_at(u, p, -v)).collect();
    let mapped_result = avoided_at(u, result, v);
    let parts = mapped.iter().chain([&mapped_result]).zip(params.iter().chain([&result]));
    if parts.into_iter().all(|(m, &x)| *m == Approx::Exact(x)) {
        return Approx::Exact(t);
    }
    approx::lambda(u, t, &mapped, mapped_result, v)
}

/// Reference `t` avoided at variance `v`.
fn avoided_ref(u: &mut Universe, t: TypeId, v: i8) -> Approx {
    if let Some(c) = avoided_class(u, t) {
        let bound = class_bound(u, c, &[]);
        let bound = avoided_at(u, bound, v);
        return approx::range(u, Approx::Exact(NOTHING), bound, v);
    }
    let (prefix, s) = match *u.ty(t) {
        Type::Sym(prefix, s) => (prefix, Some(s)),
        Type::TypeRef(prefix, _) => (Some(prefix), None),
        _ => return Approx::Exact(t),
    };
    let static_path = match (prefix.map(|p| *u.ty(p)), s) {
        (None, Some(s)) => u.is_static_symbol(s),
        (Some(Type::Sym(_, t)), _) => u.symbol(t).kind.is_type() || u.is_static_symbol(t),
        (Some(Type::This(_)), Some(s)) => u.is_static_symbol(s),
        _ => true,
    };
    if static_path {
        return Approx::Exact(t);
    }
    if let Some(alias) = prefix.and_then(|_| u.referenced_alias(t)) {
        return avoided_at(u, alias, v);
    }
    let s = s.or_else(|| u.resolve_ref(t));
    let Some(s) = s.filter(|&s| matches!(u.symbol(s).kind, Kind::Type | Kind::TypeParam)) else {
        return Approx::Exact(children_avoided(u, t, v));
    };
    let info = match prefix {
        Some(p) => u.member_info(p, s),
        None => u.info(s),
    };
    match declared_bounds(u, info) {
        Some((lo, hi)) => {
            let (l, h) = (avoided_at(u, lo, -v), avoided_at(u, hi, v));
            approx::range(u, l, h, v)
        }
        None => Approx::Exact(children_avoided(u, t, v)),
    }
}

/// The bounds of type info `info`; of a type lambda over bounds, as read from TASTy for `F[_]`,
/// the lambda over each bound, but a lower bound `Nothing` (dotty's `HKTypeLambda.boundsFromParams`).
fn declared_bounds(u: &mut Universe, info: TypeId) -> Option<(TypeId, TypeId)> {
    let Type::Lambda { binder, params, result } = *u.ty(info) else { return u.bounds(info) };
    let (lo, hi) = u.bounds(result)?;
    let params = u.params_of(params).to_vec();
    let lo = if lo == NOTHING { lo } else { u.intern_lambda(binder, &params, lo) };
    Some((lo, u.intern_lambda(binder, &params, hi)))
}

/// The class `t` refers to if it is a member of a class and not static, or reached through a
/// prefix that is not.
fn avoided_class(u: &mut Universe, t: TypeId) -> Option<SymbolId> {
    let s = match *u.ty(t) {
        Type::Sym(_, s) => s,
        Type::TypeRef(..) => u.resolve_ref(t)?,
        _ => return None,
    };
    let owner = u.symbol(s).owner?;
    let member = u.symbol(s).kind == Kind::Class && u.symbol(owner).kind == Kind::Class;
    (member && !static_prefix(u, t)).then_some(s)
}

/// Whether the named types on path `t` are static (dotty's `AvoidMap.isStaticPrefix`).
fn static_prefix(u: &mut Universe, t: TypeId) -> bool {
    let (prefix, s) = match *u.ty(t) {
        Type::Sym(prefix, s) => (prefix, s),
        Type::TypeRef(prefix, _) | Type::TermRef(prefix, _) => match u.resolve_ref(t) {
            Some(s) => (Some(prefix), s),
            None => return true,
        },
        _ => return true,
    };
    u.symbol(s).kind == Kind::Package || u.is_static_symbol(s) && prefix.is_none_or(|p| static_prefix(u, p))
}

/// Whether `t` is `scala.Any`, however its prefix is written.
fn is_any(u: &mut Universe, t: TypeId) -> bool {
    t == ANY || u.class_symbol(t).is_some_and(|c| u.class_symbol(ANY) == Some(c))
}

/// `t` with the types it is made of avoided, each at their upper bound.
fn children_avoided(u: &mut Universe, t: TypeId, v: i8) -> TypeId {
    u.map_type(t, &mut |u, x| (x != t).then(|| avoided_at(u, x, v).hi()))
}
