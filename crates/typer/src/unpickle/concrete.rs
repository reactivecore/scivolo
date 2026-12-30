// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//! The concrete method of a base class a selection read from TASTy resolves to for an abstract one.

use crate::signatures::params_sig;
use tasty::tags::PRIVATE;
use tasty::{Kind, SymbolId, TypeId, Universe};

/// Determines the member of `prefix` that a selection of method `sym`, found first in its
/// linearization, denotes: a concrete method of the same name and signature of a later base
/// class if `sym` has no body and does not hide it (dotty's `preferSym`), else `sym`. A path
/// prefix, as `xs` in `xs.head`, selects in the class of its widened type.
pub fn preferred(u: &mut Universe, prefix: TypeId, sym: SymbolId) -> SymbolId {
    if u.symbol(sym).kind != Kind::Def || u.is_concrete_library_member(sym) {
        return sym;
    }
    let widened = u.widen(prefix);
    let Some(c) = u.class_symbol(prefix).or_else(|| u.class_symbol(widened)) else { return sym };
    let (name, sig) = (u.symbol(sym).name.clone(), params_sig(u, sym));
    let bases = u.linearization(c);
    let after = bases.iter().position(|&b| Some(b) == u.symbol(sym).owner).map_or(bases.len(), |i| i + 1);
    for &base in &bases[after..] {
        for m in u.decls_named(base, name.as_str()) {
            let candidate = u.symbol(m).kind == Kind::Def && !u.symbol(m).flags.has(PRIVATE);
            if candidate && u.is_concrete_library_member(m) && params_sig(u, m) == sig && !hides(u, c, sym, m)
            {
                return m;
            }
        }
    }
    sym
}

/// Whether `o` hides `m` in class `c`: `c` declares `o`, or each parent of `c` that inherits `m`
/// does so through `o`'s class (dotty's `mapInherited`).
fn hides(u: &mut Universe, c: SymbolId, o: SymbolId, m: SymbolId) -> bool {
    let (Some(a), Some(b)) = (u.symbol(o).owner, u.symbol(m).owner) else { return false };
    if a == b || !u.derives_from(a, b) {
        return false;
    }
    let parents: Vec<SymbolId> = u.parents(c).into_iter().filter_map(|p| u.class_symbol(p)).collect();
    a == c || parents.into_iter().all(|p| !u.derives_from(p, b) || u.derives_from(p, a))
}
