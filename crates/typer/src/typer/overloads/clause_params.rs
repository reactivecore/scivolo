// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! References of a method's result to the parameters of a clause (dotty's `resultTypeApprox`).

use tasty::{Binder, Kind, NameId, ParamList, SymbolId, Type, TypeId, Universe};

/// Replaces in `result` the references to the parameters `params` of the clause `binder` of method
/// `meth` by wildcards bounded by their types.
pub fn without_params(
    u: &mut Universe,
    result: TypeId,
    (binder, params): (Binder, ParamList),
    meth: SymbolId,
) -> TypeId {
    if !refers_to_params(u, result, binder, meth) {
        return result;
    }

    let names: Vec<NameId> = u.params_of(params).iter().map(|&(n, _)| n).collect();
    let wild = u.intern_type(Type::Wildcard(None));
    let wilds = vec![wild; names.len()];
    let mut approx = Vec::new();
    for i in 0..names.len() {
        let p = u.params_of(params)[i].1;
        let p = u.subst(p, binder, &names, &wilds);
        let bounds = u.intern_type(Type::Bounds(p, p));
        approx.push(u.intern_type(Type::Wildcard(Some(bounds))));
    }
    let result = u.subst(result, binder, &names, &approx);
    u.map_type(result, &mut |u, t| match *u.ty(t) {
        Type::Sym(None, s) if is_param_of(u, s, meth) => {
            names.iter().position(|&n| u.name(n) == u.symbol(s).name).map(|i| approx[i])
        }
        _ => None,
    })
}

/// Tells whether `result` may refer to the parameters of the clause `binder` of method `meth`.
pub fn refers_to_params(u: &Universe, result: TypeId, binder: Binder, meth: SymbolId) -> bool {
    u.any_mapped_part(result, &mut |u, t| match *u.ty(t) {
        Type::Param(b, _) => b == binder,
        Type::Local(b, _) => b.0 == binder.0,
        Type::Sym(None, s) => is_param_of(u, s, meth),
        _ => false,
    })
}

fn is_param_of(u: &Universe, s: SymbolId, meth: SymbolId) -> bool {
    u.symbol(s).kind == Kind::Param && u.symbol(s).owner == Some(meth)
}
