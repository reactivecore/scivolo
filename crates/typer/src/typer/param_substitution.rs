// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Replacing references to method parameters (dotty's `substParams` with `derivedSelect`).

use tasty::{Kind, SymbolId, Type, TypeId, Universe};

/// `t` with each parameter `param` numbers replaced by its replacement, also in kept capture sets,
/// a type member of a replaced prefix selected again as a member of the new prefix, a class type
/// parameter as the argument the new prefix gives it.
pub fn substituted(
    u: &mut Universe,
    t: TypeId,
    param: &dyn Fn(&Universe, TypeId) -> Option<usize>,
    replacements: &[TypeId],
) -> TypeId {
    u.map_type_and_kept_sets(t, &mut |u, part| {
        if let Some(i) = param(u, part) {
            return replacements.get(i).copied();
        }
        if let Some((pre, name)) = u.type_ref(part) {
            let new_pre = substituted(u, pre, param, replacements);
            if new_pre == pre || !matches!(u.ty(new_pre), Type::Skolem(..) | Type::Refined(..)) {
                return None;
            }
            let alias = u.refinement_named(new_pre, name).and_then(|i| u.type_alias(i));
            return Some(alias.unwrap_or_else(|| u.intern_type(Type::TypeRef(new_pre, name))));
        }
        let Some((Some(pre), s)) = u.sym_ref(part) else { return None };
        if u.symbol(s).kind.is_term() {
            let new_pre = substituted(u, pre, param, replacements);
            let s = if new_pre == pre { s } else { u.member_on_prefix(new_pre, s) };
            let selected = u.intern_type(Type::Sym(Some(new_pre), s));
            return (new_pre != pre).then(|| refined_path(u, selected).unwrap_or(selected));
        }
        if u.symbol(s).kind == Kind::TypeParam {
            let new_pre = substituted(u, pre, param, replacements);
            return (new_pre != pre).then(|| class_param_on(u, new_pre, s));
        }
        if u.symbol(s).kind != Kind::Type {
            return None;
        }
        let new_pre = substituted(u, pre, param, replacements);
        if new_pre == pre {
            return None;
        }
        let new_pre = refined_path(u, new_pre).unwrap_or(new_pre);
        if matches!(u.ty(new_pre), Type::Skolem(..) | Type::Refined(..))
            && let Some(info) = u.refinement_info(new_pre, s)
            && let Some(alias) = u.type_alias(info)
        {
            return Some(alias);
        }
        let name = u.symbol(s).name.clone();
        let members = u.member_of_type(new_pre, &name);
        let member = members.into_iter().find(|&m| u.symbol(m).kind == Kind::Type).unwrap_or(s);
        Some(u.intern_type(Type::Sym(Some(new_pre), member)))
    })
}

/// Selects class type parameter `p` on `pre` (dotty's `NamedType.derivedSelect`): the argument
/// the base type of `pre` gives it, else `pre.p` for a wildcard argument or none.
fn class_param_on(u: &mut Universe, pre: TypeId, p: SymbolId) -> TypeId {
    match u.arg_for_param(pre, p).filter(|&a| u.bounds(a).is_none()) {
        Some(arg) => arg,
        None => u.intern_type(Type::Sym(Some(pre), p)),
    }
}

/// The path a refinement of skolem `s`'s type gives term member `m` for selection `s.m`.
fn refined_path(u: &mut Universe, t: TypeId) -> Option<TypeId> {
    let Some((Some(pre), m)) = u.sym_ref(t) else { return None };
    if !matches!(u.ty(pre), Type::Skolem(..)) || !u.symbol(m).kind.is_term() {
        return None;
    }
    let name = u.interned_name(m);
    let info = u.term_refinement_named(pre, name)?;
    match *u.ty(info) {
        Type::Sym(_, p) if u.symbol(p).kind.is_term() => Some(info),
        Type::TermRef(..) => Some(info),
        _ => None,
    }
}
