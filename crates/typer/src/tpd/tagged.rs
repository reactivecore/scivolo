// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/staging/HealType.scala

use tasty::{SymbolId, Type, TypeId, Universe};

/// A reference to an abstract type that a quote's tag `Type[T]` can stand for.
#[derive(Clone, Copy)]
pub struct TaggedType {
    /// The type the tag is keyed by, a `Sym` type: `T` without a prefix for `T` or `C.this.T`,
    /// else `p.T`.
    pub tpe: TypeId,
    /// The type's symbol.
    pub sym: SymbolId,
    /// The root of its path: the local definition or the class of `this` it starts at.
    pub root: SymbolId,
}

/// Determines the tag key of type reference `t` (dotty's `healTypeRef`): a type `T` without a
/// prefix or through its owner's `this`, as `T`, or a type member of a stable path of terms
/// that is not static, `field.T` or `a.b.T`, as itself. Returns `None` for other types and
/// for terms.
pub fn tagged_type(u: &mut Universe, t: TypeId) -> Option<TaggedType> {
    let (prefix, sym) = match *u.ty(t) {
        Type::Sym(p, s) => (p, s),
        Type::TypeRef(p, _) => (Some(p), u.resolve_ref(t)?),
        _ => return None,
    };
    if u.symbol(sym).kind.is_term() {
        return None;
    }
    match prefix {
        None => Some(TaggedType { tpe: t, sym, root: sym }),
        Some(p) if let Some(c) = u.this_of(p) => {
            let root = u.class_symbol(c)?;
            let tpe = u.intern_type(Type::Sym(None, sym));
            Some(TaggedType { tpe, sym, root })
        }
        Some(p) => {
            let (root, path) = path_root(u, p)?;
            let tpe = u.intern_type(Type::Sym(Some(path), sym));
            Some(TaggedType { tpe, sym, root })
        }
    }
}

/// The local value or class of `this` that term path `p` starts at, unless a part is a static
/// term or the `this` of a static object (dotty's `levelInconsistentRootOfPath`), and `p` with
/// references to symbols, the class of `this` without a prefix.
fn path_root(u: &mut Universe, p: TypeId) -> Option<(SymbolId, TypeId)> {
    let (q, sym) = match *u.ty(p) {
        Type::This(c) => {
            let class = u.class_symbol(c).filter(|&c| !u.is_static_module(c))?;
            let class_ref = u.intern_type(Type::Sym(None, class));
            return Some((class, u.intern_type(Type::This(class_ref))));
        }
        Type::Sym(q, s) => (q, Some(s)),
        Type::TermRef(q, _) => (Some(q), u.resolve_ref(p)),
        _ => return None,
    };
    if sym.is_some_and(|s| !u.symbol(s).kind.is_term() || u.is_static_symbol(s)) {
        return None;
    }
    match (q, sym) {
        (None, sym) => sym.map(|s| (s, p)),
        (Some(q), Some(s)) => {
            let (root, q) = path_root(u, q)?;
            Some((root, u.intern_type(Type::Sym(Some(q), s))))
        }
        (Some(q), None) => path_root(u, q).map(|(root, _)| (root, p)),
    }
}
