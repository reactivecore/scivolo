// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/SyntheticMembers.scala

use super::case_members::case_accessors;
use crate::Lower;
use crate::definitions::type_ref;
use tasty::{SymbolId, Type, TypeId};

/// The type `new C[Ts]` creates and the types of the parameters of constructor `ctor` of case
/// class `c`, `Ts` the constructor's type parameters instantiated from above (dotty's
/// `instantiate(fromBelow = false)`): each its upper bound, with a wildcard for itself where the
/// upper bound mentions it (`Ordered[?]` of `T <: Ordered[T]`), the parameters before it
/// instantiated.
pub fn instantiated_constructor(l: &mut Lower, c: SymbolId, ctor: SymbolId) -> (TypeId, Vec<TypeId>) {
    let accessors = case_accessors(l, c);
    let info = l.u.info(ctor);
    let Some((binder, names, bounds, result)) =
        l.u.poly(info).map(|p| (p.binder, p.names(), p.param_types(), p.result))
    else {
        let types = accessors.into_iter().map(|a| l.u.info(a)).collect();
        return (type_ref(l.u, c), types);
    };
    let mut his: Vec<TypeId> = Vec::new();
    for (i, &bounds) in bounds.iter().enumerate() {
        let hi = l.u.bounds(bounds).map_or(bounds, |(_, hi)| hi);
        let hi = l.u.subst(hi, binder, &names[..i], &his);
        let inst = match mentions_param(l, hi, binder, (names[i], i)) {
            true => l.u.map_type(hi, &mut |u, x| {
                let wildcard = u.intern_type(Type::Bounds(tasty::NOTHING, tasty::ANY));
                is_param(u, x, binder, (names[i], i)).then_some(wildcard)
            }),
            false => hi,
        };
        his.push(inst);
    }
    for i in (0..his.len()).rev() {
        his[i] = l.u.subst(his[i], binder, &names, &his);
    }
    let method = l.u.subst(result, binder, &names, &his);
    let method = subst_type_params(l, method, ctor, &his);
    let types = l.u.method(method).map(|m| m.param_types());
    let types = types.unwrap_or_else(|| accessors.into_iter().map(|a| l.u.info(a)).collect());
    (crate::definitions::applied(l.u, c, his), types)
}

/// Replaces the references to the type parameters of method `m` in `t` by `args`.
fn subst_type_params(l: &mut Lower, t: TypeId, m: SymbolId, args: &[TypeId]) -> TypeId {
    let tparams = l.u.type_params(m);
    l.u.map_type(t, &mut |u, x| match *u.ty(x) {
        Type::Sym(None, s) => tparams.iter().position(|&p| p == s).and_then(|i| args.get(i).copied()),
        _ => None,
    })
}

/// Whether `t` mentions parameter `name`, the `index`th, of type lambda `binder`.
fn mentions_param(
    l: &mut Lower,
    t: TypeId,
    binder: tasty::Binder,
    (name, index): (tasty::NameId, usize),
) -> bool {
    l.u.any_part(t, &mut |u, x| is_param(u, x, binder, (name, index)))
}

/// Whether `t` is parameter `name`, the `index`th, of type lambda `binder`.
fn is_param(
    u: &tasty::Universe,
    t: TypeId,
    binder: tasty::Binder,
    (name, index): (tasty::NameId, usize),
) -> bool {
    match *u.ty(t) {
        Type::Local(b, n) => b.0 == binder.0 && n == name,
        Type::Param(b, i) => b == binder && i as usize == index,
        _ => false,
    }
}

/// The element type `T` of repeated parameter type `<repeated>[T]`.
pub fn repeated_elem(l: &mut Lower, t: TypeId) -> Option<TypeId> {
    let (c, args) = l.u.applied(t).map(|(c, a)| (c, a.to_vec()))?;
    let class = l.u.class_symbol(c)?;
    (args.len() == 1 && l.is_known(class, crate::definitions::Known::Repeated)).then(|| args[0])
}
