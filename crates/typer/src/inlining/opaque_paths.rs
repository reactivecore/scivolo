//! Paths through the proxies of objects with opaque types in an inline expansion.

use super::avoid::mentions_any;
use tasty::{SymbolId, Type, TypeId};

/// Determines whether value reference `t` is, by the infos of `locals`, a path refined by the
/// right-hand sides of its opaque types, as `Ids$_this` of type `Ids.type { type Id = Int }`, or
/// one selected from such a path; that type stands for the value at any variance.
pub fn is_opaque_path(u: &mut tasty::Universe, mut t: TypeId, locals: &[SymbolId]) -> bool {
    while let Some((prefix, x)) = u.path_ref(t)
        && !u.is_type_symbol(x)
    {
        t = match prefix {
            None if locals.contains(&x) => u.info(x),
            Some(p) if mentions_any(u, p, locals) => p,
            _ => return false,
        };
    }
    let refined = matches!(u.ty(t), Type::Refined(..));
    while let Type::Refined(parent, ..) = *u.ty(t) {
        t = parent;
    }
    refined && u.is_singleton(t)
}

/// Determines whether each value reference in `t` to one of `locals` is an opaque path.
pub fn only_opaque_paths(u: &mut tasty::Universe, t: TypeId, locals: &[SymbolId]) -> bool {
    if !mentions_any(u, t, locals) {
        return true;
    }
    if u.path_ref(t).is_some_and(|(_, x)| !u.is_type_symbol(x)) {
        return is_opaque_path(u, t, locals);
    }
    let parts: Vec<TypeId> = u.parts(t).collect();
    !parts.is_empty() && parts.into_iter().all(|p| only_opaque_paths(u, p, locals))
}
