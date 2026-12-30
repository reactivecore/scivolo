// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeComparer.scala
//! The parameter clauses of an overriding and an overridden method compared as dotty's
//! `compareMethod` and `comparePoly` do.

use super::super::Typer;
use super::overriding_aliases::conforms_after_typer;
use tasty::{Binder, Kind, NameId, SymbolId, Type, TypeId};

/// A parameter clause of a method type.
pub struct Clause {
    pub is_type: bool,
    pub implicit: bool,
    pub binder: Binder,
    pub params: Vec<(NameId, TypeId)>,
    pub result: TypeId,
}

/// The leading parameter clause of method type `info`, if it has one.
pub fn clause(t: &Typer<'_>, info: TypeId) -> Option<Clause> {
    let (is_type, implicit, binder, params, result) = match *t.u.ty(info) {
        Type::Poly { binder, params, result } => (true, false, binder, params, result),
        Type::Method { binder, params, result, implicit, .. } => (false, implicit, binder, params, result),
        _ => return None,
    };
    Some(Clause { is_type, implicit, binder, params: t.u.params_of(params).to_vec(), result })
}

/// The type of member `s` of `prefix`, its references to its own type parameters made references
/// to the parameters of its polymorphic type before it is seen from `prefix`.
pub fn own_params_info(t: &mut Typer<'_>, prefix: TypeId, s: SymbolId) -> TypeId {
    let own = t.u.type_params(s);
    let owner = t.u.symbol(s).owner.filter(|&o| t.u.symbol(o).kind == Kind::Class);
    let Some(owner) = owner.filter(|_| !own.is_empty()) else { return t.u.own_member_info(prefix, s) };
    let mut info = t.u.info(s);
    let mut offset = 0;
    for (binder, n) in t.u.poly_binders(info) {
        info = type_param_refs(t, info, own.get(offset..offset + n).unwrap_or_default(), binder);
        offset += n;
    }
    t.u.as_seen_from(info, prefix, owner)
}

/// Whether clause `a` of an overriding method may override clause `b`, both of a kind and of a
/// length: an implicit or `using` clause only by another, type parameters only by ones whose
/// bounds contain `b`'s.
pub fn clause_overrides(t: &mut Typer<'_>, a: &Clause, b: &Clause) -> bool {
    if b.implicit && !a.implicit {
        return false;
    }
    if !a.is_type {
        return true;
    }
    let pairs: Vec<(TypeId, TypeId)> =
        a.params.iter().zip(&b.params).map(|(&(_, x), &(_, y))| (x, y)).collect();
    pairs.into_iter().all(|(ia, ib)| {
        let ib = t.u.with_binder(ib, (b.binder, &b.params), a.binder);
        bounds_contain(t, (ia, ib))
    })
}

/// Whether bounds `infos.0` contain bounds `infos.1`.
fn bounds_contain(t: &mut Typer<'_>, (ia, ib): (TypeId, TypeId)) -> bool {
    let (Some((lo_a, hi_a)), Some((lo_b, hi_b))) = (split_bounds(t, ia), split_bounds(t, ib)) else {
        return true;
    };
    conforms_after_typer(t, lo_a, lo_b) && conforms_after_typer(t, hi_b, hi_a)
}

/// The lower and upper bound of type member or parameter info `info`, those of a higher-kinded
/// one as type lambdas, but a lower bound `Nothing` (dotty's `HKTypeLambda.boundsFromParams`).
pub fn split_bounds(t: &mut Typer<'_>, info: TypeId) -> Option<(TypeId, TypeId)> {
    match *t.u.ty(info) {
        Type::Alias(a) => Some((a, a)),
        Type::Bounds(lo, hi) => Some((lo, hi)),
        Type::Lambda { binder, params, result } => Some(match t.u.bounds(result) {
            Some((lo, hi)) => {
                let nothing = t.u.is_nothing_ref(lo) || t.u.resolve_ref(lo) == Some(t.u.defn().nothing);
                let mut lambda = |x| t.u.intern_type(Type::Lambda { binder, params, result: x });
                (if nothing { lo } else { lambda(lo) }, lambda(hi))
            }
            None => (info, info),
        }),
        _ => None,
    }
}

/// The term parameter clauses of a method, each its binder and parameters.
pub type TermClauses = [(Binder, Vec<(NameId, TypeId)>)];

/// Skolems of the types of the parameters of `clauses`, by binder, standing for references to
/// those parameters as dotty's `TermParamRef`s, whose underlying types are the parameters' types.
pub fn param_skolems(t: &mut Typer<'_>, clauses: &TermClauses) -> Vec<(Binder, Vec<TypeId>)> {
    let mut skolems: Vec<(Binder, Vec<TypeId>)> = Vec::new();
    for (binder, params) in clauses {
        let made = params.iter().map(|&(_, info)| {
            let info = params_as_skolems(t, info, &skolems);
            t.u.fresh_skolem(info)
        });
        let made = made.collect();
        skolems.push((*binder, made));
    }
    skolems
}

/// `ty` with its references to the parameters of `skolems`'s binders replaced by their skolems.
pub fn params_as_skolems(t: &mut Typer<'_>, ty: TypeId, skolems: &[(Binder, Vec<TypeId>)]) -> TypeId {
    t.u.map_type(ty, &mut |u, x| {
        let Type::Param(binder, i) = *u.ty(x) else { return None };
        let (_, made) = skolems.iter().find(|(b, _)| *b == binder)?;
        made.get(i as usize).copied()
    })
}

/// `ty` with references to type parameters `params` made references to parameters of `binder`.
fn type_param_refs(t: &mut Typer<'_>, ty: TypeId, params: &[SymbolId], binder: Binder) -> TypeId {
    t.u.map_type(ty, &mut |u, x| {
        let Some((None, s)) = u.sym_ref(x) else { return None };
        params.iter().position(|&p| p == s).map(|i| u.intern_type(Type::Param(binder, i as u32)))
    })
}
