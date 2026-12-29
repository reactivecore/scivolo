// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Expected types of implicit searches with type variables: what a search looks for in their
//! place, ones too unspecific to search; variables settled by their bounds.

use super::super::type_ops::TypeOps;
use super::super::wild_approx::selected_prefix;
use tasty::{Type, TypeId, TypeVars, Universe, VarId};

/// What the search looks for in place of `tpe` (dotty's `wildApprox`): the upper bound of an
/// uninstantiated type variable bounded from above only; that bound applied to the arguments
/// of such a variable applied, if it is a class taking as many; an intersection with such
/// sides with each side so.
pub fn var_upper_bound(ty: &mut TypeOps<'_>, tpe: TypeId) -> Option<TypeId> {
    let tpe = ty.zonk(tpe);
    let (var, args) = match *ty.u.ty(tpe) {
        Type::Var(v) => (v, None),
        Type::Applied(c, args) => (ty.u.var(c)?, Some(args)),
        Type::And(a, b) => {
            let (x, y) = (var_upper_bound(ty, a), var_upper_bound(ty, b));
            if x.is_none() && y.is_none() {
                return None;
            }
            return Some(ty.u.glb_in(x.unwrap_or(a), y.unwrap_or(b), ty.constraint));
        }
        _ => return None,
    };
    let (lo, hi) = ty.constraint.bounds(var);
    if lo != tasty::NOTHING || ty.is_exactly_any(hi) {
        return None;
    }
    let hi = ty.zonk(hi);
    let Some(args) = args else { return Some(hi) };
    let class = ty.u.class_symbol(hi).filter(|_| ty.u.sym_of(hi).is_some())?;
    (ty.u.type_params(class).len() == ty.u.types_of(args).len())
        .then(|| ty.u.intern_type(Type::Applied(hi, args)))
}

/// `tpe` with its type variables whose bounds hold one type only instantiated to it, or
/// to their upper bound if their lower bound is not normal and both normalize alike, dealiased
/// with their annotations kept, and so those of the instances (dotty's `replaceSingletons`).
pub fn determined(ty: &mut TypeOps<'_>, tpe: TypeId) -> TypeId {
    let mut tpe = ty.zonk(tpe);
    for _ in 0..4 {
        let mut changed = false;
        for v in ty.open_vars(tpe) {
            let (lo, hi) = ty.constraint.bounds(v);
            let normal = ty.u.normalized(lo);
            if normal != lo && normal == ty.u.normalized(hi) {
                let inst = ty.u.replacement(hi);
                ty.constraint.instantiate(v, inst);
                changed = true;
            } else if lo == hi
                || dealiased_parts(ty, lo) == dealiased_parts(ty, hi)
                || is_singleton(ty, lo, hi)
            {
                let lo = ty.zonk(lo);
                let lo = ty.simplified(lo);
                let inst = ty.u.replacement(lo);
                ty.constraint.instantiate(v, inst);
                changed = true;
            }
        }
        tpe = ty.zonk(tpe);
        if !changed {
            break;
        }
    }
    tpe
}

/// Tells whether bounds `lo` and `hi`, neither of them a type variable, hold one type only (dotty's
/// `hi frozen_<:< lo` in `replaceSingletons`); not for the conflicting bounds of `t` in
/// `case _: Foo[t]` with `trait Foo[X >: Any <: Nothing]`, which is no type variable in dotty.
fn is_singleton(ty: &mut TypeOps<'_>, lo: TypeId, hi: TypeId) -> bool {
    let bounded = lo != tasty::NOTHING && hi != tasty::ANY && ty.u.var(lo).or(ty.u.var(hi)).is_none();
    bounded
        && ty.u.is_subtype_frozen_in(hi, lo, ty.constraint)
        && ty.u.is_subtype_frozen_in(lo, hi, ty.constraint)
}

/// Dealiases `tpe` zonked and the aliases among its parts, also those of an alias's right-hand
/// side.
pub fn dealiased_parts(ty: &mut TypeOps<'_>, tpe: TypeId) -> TypeId {
    let tpe = ty.zonk(tpe);
    deep_dealiased(ty.u, tpe)
}

/// `t` with the aliases among its parts dealiased, also those of an alias's right-hand side; match
/// aliases kept.
fn deep_dealiased(u: &mut Universe, t: TypeId) -> TypeId {
    u.map_type(t, &mut |u, x| {
        let d = u.dealias_keep_match(x);
        (d != x).then(|| deep_dealiased(u, d))
    })
}

/// Whether `tpe`, without `| Null`, is `Any`, `AnyRef`, or a type with such an upper bound for its
/// uninstantiated type variables (`open_upper_bound`), which no search may answer (dotty's
/// `isUnderspecified`).
pub fn is_underspecified(ty: &mut TypeOps<'_>, tpe: TypeId) -> bool {
    let tpe = ty.zonk(tpe);
    let upper = open_upper_bound(ty, tpe, &mut Vec::new()).unwrap_or(tpe);
    let stripped = ty.strip_null(upper);
    let tpe = ty.u.dealias(stripped);
    let node = *ty.u.ty(tpe);

    let class = match node {
        Type::Sym(_, s) => Some(s),
        Type::TypeRef(p, n) => ty.u.resolve(p, n, true),
        _ => None,
    };
    let b = ty.u.defn();
    class.is_some_and(|c| c == b.any || c == b.object)
}

/// Determines the upper bound of `tpe` where it is made of uninstantiated type variables, as
/// `T`, `T & A`, `T | A` or `F[A]`, with that of each variable in its place; `None` if it is not,
/// and `Any` for a variable met again among `seen` and for a member selected on a variable, as `x.St`
/// for argument `x: S { type St = A }` of `def q(s: S): In[s.St]` (the bound of dotty's `wildApprox`).
pub fn open_upper_bound(ty: &mut TypeOps<'_>, tpe: TypeId, seen: &mut Vec<VarId>) -> Option<TypeId> {
    let tpe = ty.zonk(tpe);
    if selected_prefix(ty.u, tpe).is_some() {
        return Some(tasty::ANY);
    }
    match *ty.u.ty(tpe) {
        Type::Var(v) if seen.contains(&v) => Some(tasty::ANY),
        Type::Var(v) => {
            seen.push(v);
            let hi = whole_upper_bound(ty, v);
            let upper = open_upper_bound(ty, hi, seen).unwrap_or(hi);
            seen.pop();
            Some(upper)
        }
        Type::Applied(tycon, args) => {
            let upper = open_upper_bound(ty, tycon, seen)?;
            let arity = match ty.u.lambda(upper).map(|l| l.names().len()) {
                Some(arity) => arity,
                None => ty.u.class_symbol(upper).map_or(0, |c| ty.u.type_params(c).len()),
            };
            if arity != ty.u.types_of(args).len() {
                return Some(tasty::ANY);
            }
            let applied = ty.u.intern_type(Type::Applied(upper, args));
            Some(ty.u.beta_reduced(applied))
        }
        Type::And(a, b) => {
            let (x, y) = open_upper_bounds(ty, (a, b), seen)?;
            Some(ty.u.glb_in(x, y, ty.constraint))
        }
        Type::Or(a, b, _) => {
            let (x, y) = open_upper_bounds(ty, (a, b), seen)?;
            Some(ty.u.lub_in(x, y, ty.constraint))
        }
        _ => None,
    }
}

/// Gives the upper bound of `v`, as the intersection it is declared with where the constraint keeps
/// only one side for the whole: `AnyRef & Matchable` for `AnyRef`, which a search may answer.
fn whole_upper_bound(ty: &mut TypeOps<'_>, v: VarId) -> TypeId {
    let (_, hi) = ty.constraint.bounds(v);
    let Some(declared) = ty.constraint.declared_upper(v) else { return hi };
    let dealiased = ty.u.dealias(declared);
    let same = matches!(ty.u.ty(dealiased), Type::And(..))
        && ty.u.is_subtype_frozen_in(hi, dealiased, ty.constraint)
        && ty.u.is_subtype_frozen_in(dealiased, hi, ty.constraint);

    if same { dealiased } else { hi }
}

/// Determines the upper bounds of both sides of an intersection or union (`open_upper_bound`), a
/// side without type variables as it is; `None` if neither has any.
fn open_upper_bounds(
    ty: &mut TypeOps<'_>,
    (a, b): (TypeId, TypeId),
    seen: &mut Vec<VarId>,
) -> Option<(TypeId, TypeId)> {
    let (x, y) = (open_upper_bound(ty, a, seen), open_upper_bound(ty, b, seen));
    (x.is_some() || y.is_some()).then(|| (x.unwrap_or(a), y.unwrap_or(b)))
}
