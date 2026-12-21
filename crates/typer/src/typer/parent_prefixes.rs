//! The objects whose members the parents of classpath and Java classes select.

use tasty::{SymbolId, Type, Universe};

/// Determines the classes of the objects that the parents of class `c`, read from TASTy or a Java
/// source, select from: `Fac`'s module class for a parent `Fac.Delegate`; none for a class of the
/// unit's Scala sources.
pub fn parent_prefix_classes(u: &mut Universe, c: SymbolId) -> Vec<SymbolId> {
    if u.symbol(c).tree.is_none() && !u.is_from_classfile(c) {
        return Vec::new();
    }
    let mut paths = Vec::new();
    for mut t in u.parents(c) {
        while let Type::Applied(p, _) | Type::TypeRef(p, _) | Type::TermRef(p, _) | Type::Sym(Some(p), _) =
            *u.ty(t)
        {
            paths.extend(matches!(u.ty(p), Type::TermRef(..)).then_some(p));
            t = p;
        }
    }
    paths.into_iter().filter_map(|p| u.resolve_ref(p).and_then(|s| u.module_class(s))).collect()
}
