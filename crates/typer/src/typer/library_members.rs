//! Members that a method type read from TASTy selects on its parameters.

use tasty::{Binder, Kind, NameId, Type, TypeId, Universe};

/// The most parameters whose types lead to one another, as `x: X` with `X <: Y`.
const MAX_PARAM_CHAIN: usize = 16;

/// The parameters of a method type and of its results: their binder and their names and types.
type Clauses = Vec<(Binder, Vec<(NameId, TypeId)>)>;

/// Refers by symbol to the members that method type `info` selects by name on its parameters, as TASTy
/// writes `a.in.T` of `def f(a: A): In[a.in.T]`: the types of the parameters tell the members, which a type
/// variable in the place of `a` does not.
pub fn members_by_symbol(u: &mut Universe, info: TypeId) -> TypeId {
    let by_name = u.any_part(info, &mut |u, part| match *u.ty(part) {
        Type::TypeRef(p, _) | Type::TermRef(p, _) => is_param(u, p),
        _ => false,
    });
    if !by_name {
        return info;
    }

    let mut clauses = Clauses::new();
    let mut t = info;
    while let Type::Method { binder, params, result, .. } | Type::Poly { binder, params, result } = *u.ty(t) {
        clauses.push((binder, u.params_of(params).to_vec()));
        t = result;
    }
    selected_by_symbol(u, info, &clauses)
}

/// Checks whether `t` is a parameter of a method, by its place, its name or its symbol.
fn is_param(u: &Universe, t: TypeId) -> bool {
    match *u.ty(t) {
        Type::Param(..) | Type::Local(..) => true,
        Type::Sym(None, s) => u.symbol(s).kind == Kind::Param,
        _ => false,
    }
}

fn selected_by_symbol(u: &mut Universe, t: TypeId, clauses: &Clauses) -> TypeId {
    u.map_type(t, &mut |u, part| {
        let (Type::TypeRef(prefix, _) | Type::TermRef(prefix, _)) = *u.ty(part) else { return None };
        if !u.any_part(prefix, &mut |u, x| is_param(u, x)) {
            return None;
        }
        let selected = with_param_types(u, part, clauses);
        let member = u.resolve_ref(selected)?;
        let prefix = selected_by_symbol(u, prefix, clauses);
        Some(u.intern_type(Type::Sym(Some(prefix), member)))
    })
}

/// Replaces the parameters in `t` by their types, a type parameter by its upper bound.
fn with_param_types(u: &mut Universe, mut t: TypeId, clauses: &Clauses) -> TypeId {
    for _ in 0..MAX_PARAM_CHAIN {
        let next = u.map_type(t, &mut |u, part| {
            let tpe = param_type(u, part, clauses)?;
            Some(u.bounds(tpe).map_or(tpe, |(_, hi)| hi))
        });
        if next == t {
            break;
        }
        t = next;
    }
    t
}

fn param_type(u: &Universe, t: TypeId, clauses: &Clauses) -> Option<TypeId> {
    let params = |b: Binder| clauses.iter().find(|(binder, _)| binder.0 == b.0 && binder.1 == b.1);
    match *u.ty(t) {
        Type::Param(b, i) => params(b)?.1.get(i as usize).map(|&(_, tpe)| tpe),
        Type::Local(b, name) => {
            let all = clauses.iter().filter(|(binder, _)| binder.0 == b.0).flat_map(|(_, params)| params);
            all.into_iter().find(|(n, _)| *n == name).map(|&(_, tpe)| tpe)
        }
        _ => None,
    }
}
