// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//! The member a selection read from TASTy resolves to: a concrete method of a base class for an
//! abstract one, one of matching members of an intersection's sides (dotty's `mergeSingleDenot`).

use crate::signatures::params_sig;
use tasty::tags::{PRIVATE, PRIVATEqualified, PROTECTED, PROTECTEDqualified};
use tasty::{Kind, SymbolId, TypeId, Universe};

/// Determines the member of `prefix` that a selection of method `sym`, found first in its
/// linearization, denotes: a concrete method of the same name and signature of a later base
/// class if `sym` has no body and does not hide it (dotty's `preferSym`), else `sym`. A path
/// prefix, as `xs` in `xs.head`, selects in the class of its widened type.
pub fn preferred(u: &mut Universe, prefix: TypeId, sym: SymbolId) -> SymbolId {
    if u.symbol(sym).kind != Kind::Def || is_concrete(u, sym) {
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
            if candidate && is_concrete(u, m) && params_sig(u, m) == sig && !hides(u, c, sym, m) {
                return m;
            }
        }
    }
    sym
}

/// Determines the member a selection on `prefix` denotes of `found`, members of the same name and
/// signature from the sides of an intersection, as `Denotation.meet` merges them (dotty's
/// `mergeSingleDenot`): the one `symScore` allows whose type conforms to the other's, else the
/// one `symScore` prefers, recorded as the joint member of both with the meet of their types;
/// none where the types have no meet and dotty keeps both, overloaded.
pub fn merged(u: &mut Universe, prefix: TypeId, found: &[SymbolId]) -> Option<SymbolId> {
    let (&first, rest) = found.split_first()?;
    rest.iter().try_fold(first, |a, &b| {
        let s = score(u, prefix, a, b);
        let (ia, ib) = (u.side_member_info(prefix, a), u.side_member_info(prefix, b));
        let (ra, rb) = u.aligned_results((a, ia), (b, ib));
        if s <= 0 && u.is_subtype(rb, ra) {
            return Some(b);
        }
        if s >= 0 && u.is_subtype(ra, rb) {
            return Some(a);
        }
        u.info_meet(ia, ib)?;
        let joint = if s >= 0 { a } else { b };
        u.set_joint_member(prefix, joint, (a, b));
        Some(joint)
    })
}

/// Positive to pick `a`, negative to pick `b` (dotty's `symScore`): the concrete one, the one
/// whose owner comes first in `prefix`'s base classes, the one more visible, the method.
fn score(u: &mut Universe, prefix: TypeId, a: SymbolId, b: SymbolId) -> i32 {
    let (ca, cb) = (is_concrete(u, a), is_concrete(u, b));
    if ca != cb {
        return if ca { 1 } else { -1 };
    }
    if let (Some(oa), Some(ob)) = (u.symbol(a).owner, u.symbol(b).owner)
        && oa != ob
    {
        if u.derives_from(oa, ob) {
            return 1;
        }
        if u.derives_from(ob, oa) {
            return -1;
        }
        if let Some(first) = u.base_classes(prefix).into_iter().find(|&c| c == oa || c == ob) {
            return if first == oa { 1 } else { -1 };
        }
    }
    let (va, vb) = (visibility(u, a), visibility(u, b));
    if va != vb {
        return if va > vb { 1 } else { -1 };
    }
    match (u.symbol(a).kind == Kind::Def, u.symbol(b).kind == Kind::Def) {
        (true, false) => 1,
        (false, true) => -1,
        _ => 0,
    }
}

/// How far library member `s` is visible, as its access boundary is wide: private, protected or
/// qualified, public.
fn visibility(u: &Universe, s: SymbolId) -> u8 {
    let flags = u.symbol(s).flags;
    if flags.has(PRIVATE) {
        return 0;
    }
    u8::from(![PRIVATEqualified, PROTECTED, PROTECTEDqualified].iter().any(|&f| flags.has(f))) + 1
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
