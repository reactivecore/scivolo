// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/NamerOps.scala
//! The method type of a constructor with the type it constructs (dotty's `effectiveResultType`),
//! where its definition has the result `Unit`.

use names::nme;
use tasty::tags::TRACKED;
use tasty::{Binder, Kind, ParamList, SymbolId, Type, TypeId, Universe};

/// The parameter clauses of a method type, by binder.
type Clauses = Vec<(Binder, ParamList)>;

/// Determines the type of `s` selected from `prefix`, `info` unless `s` is a constructor: then
/// `info` with its `Unit` result replaced by its class, as `prefix` refers to it unless the class
/// is static or `prefix` a package path, applied to its type parameters (dotty's
/// `effectiveResultType`).
pub fn effective_constructor_info(
    u: &mut Universe,
    s: SymbolId,
    info: TypeId,
    prefix: Option<TypeId>,
) -> TypeId {
    let sym = u.symbol(s);
    let Some(owner) = sym.owner.filter(|_| sym.name == nme::CONSTRUCTOR && sym.kind == Kind::Def) else {
        return info;
    };
    let tycon = prefix.map(|p| u.applied(p).map_or(p, |(tc, _)| tc));
    let package = |u: &Universe, p: Option<TypeId>| {
        p.is_some_and(|p| matches!(u.ty(p), Type::PackageName(_)) || u.package_of(p).is_some())
    };
    let fixed = u.is_static_symbol(owner) && !u.sees_opaques(owner);
    let class = match tycon {
        Some(tc) if !fixed && u.sym_ref(tc).is_some_and(|(p, c)| c == owner && !package(u, p)) => tc,
        _ => crate::defn::type_ref(u, owner),
    };
    match *u.ty(info) {
        Type::Poly { binder, params, result } => {
            let arity = u.params_of(params).len();
            let args: Vec<_> = (0..arity).map(|i| u.intern_type(Type::Param(binder, i as u32))).collect();
            let class = u.intern_applied(class, &args);
            let result = with_final_result(u, owner, (result, class), &mut Vec::new());
            u.intern_type(Type::Poly { binder, params, result })
        }
        _ => with_final_result(u, owner, (info, class), &mut Vec::new()),
    }
}

/// Determines method type `t` of a constructor of `owner` with its final result, if `Unit`,
/// replaced by `class`, refined by the tracked parameters of the clauses `outer` and of `t`.
fn with_final_result(
    u: &mut Universe,
    owner: SymbolId,
    (t, class): (TypeId, TypeId),
    outer: &mut Clauses,
) -> TypeId {
    let node = *u.ty(t);
    let result = match node {
        Type::Method { binder, params, result, implicit, contextual } => {
            outer.push((binder, params));
            let result = with_final_result(u, owner, (result, class), outer);
            return u.intern_type(Type::Method { binder, params, result, implicit, contextual });
        }
        _ if u.class_symbol(t) == Some(u.defn().unit) => class,
        _ if u.class_symbol(t) == Some(owner) && without_refinements(u, t) == t => t,
        _ => return t,
    };
    outer.iter().fold(result, |r, &clause| add_param_refinements(u, owner, r, clause))
}

/// Refines `class`, the type a constructor of class `owner` constructs, by `{ val p: p.type }`
/// for each tracked parameter `p` of the clause `params` of the method type `binder` (dotty's
/// `addParamRefinements`).
fn add_param_refinements(
    u: &mut Universe,
    owner: SymbolId,
    class: TypeId,
    (binder, params): (Binder, ParamList),
) -> TypeId {
    let names: Vec<_> = u.params_of(params).iter().map(|&(n, _)| n).collect();
    names.into_iter().enumerate().fold(class, |class, (i, name)| {
        let decls = u.decl(owner, name).unwrap_or_default();
        if !decls.iter().any(|&d| u.symbol(d).flags.has(TRACKED)) {
            return class;
        }
        let param = u.intern_type(Type::Param(binder, i as u32));
        u.intern_type(Type::Refined(class, name, param))
    })
}

/// Strips the refinements around the class type of `t`.
pub fn without_refinements(u: &Universe, mut t: TypeId) -> TypeId {
    while let Type::Refined(parent, ..) = *u.ty(t) {
        t = parent;
    }
    t
}
