// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//! The member a selection of an abstract method resolves to where a base class has a concrete
//! one (dotty's `mergeSingleDenot` preferring the concrete symbol).

use crate::signatures::params_sig;
use tasty::tags::PRIVATE;
use tasty::{Kind, SymbolId, TypeId, Universe};

/// Determines the member of `prefix` that a selection of method `sym`, found first in its
/// linearization, denotes: a concrete method of the same name and signature of a later base
/// class if `sym` has no body and does not hide it (dotty's `preferSym`), else `sym`.
pub fn preferred(u: &mut Universe, prefix: TypeId, sym: SymbolId) -> SymbolId {
    if u.symbol(sym).kind != Kind::Def || is_concrete(u, sym) {
        return sym;
    }
    let Some(c) = u.class_symbol(prefix) else { return sym };
    let (name, sig) = (u.symbol(sym).name.clone(), params_sig(u, sym));
    let bases = u.linearization(c);
    let after = bases.iter().position(|&b| Some(b) == u.symbol(sym).owner).map_or(bases.len(), |i| i + 1);
    for &base in &bases[after..] {
        for m in u.decls_named(base, name.as_str()) {
            let candidate = u.symbol(m).kind == Kind::Def && !u.symbol(m).flags.has(PRIVATE);
            if candidate && is_concrete(u, m) && params_sig(u, m) == sig && !hides(u, c, sym, m) {
                return m;
            }
        }
    }
    sym
}

/// Whether library member `s` has a body.
fn is_concrete(u: &Universe, s: SymbolId) -> bool {
    u.body(s).is_some() || u.is_concrete_classfile_member(s)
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
