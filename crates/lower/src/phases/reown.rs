use crate::Lower;
use names::nme;
use tasty::SymbolId;

/// Makes `new` the owner of each of `defined`, the definitions of a tree moved into method `new`,
/// that no other one of them owns, itself or through the local dummy of a class; the `$lzyINIT`
/// method of a lazy value among them counts as one of them, as it owns the definitions of the
/// value's right-hand side.
pub fn reown_outermost(l: &mut Lower, defined: &[SymbolId], new: SymbolId) {
    let inits: Vec<SymbolId> =
        defined.iter().filter_map(|s| l.lazies.members.get(s).map(|m| m.init)).collect();
    for &sym in defined {
        let owner = l.u.symbol(sym).owner.map(|o| past_local_dummy(l, o));
        if owner.is_none_or(|o| !defined.contains(&o) && !inits.contains(&o)) {
            l.u.set_owner(sym, new);
        }
    }
}

/// The class whose statements `owner` owns the definitions of, if a local dummy, else `owner`.
fn past_local_dummy(l: &Lower, owner: SymbolId) -> SymbolId {
    let s = l.u.symbol(owner);
    s.owner.filter(|_| s.name.starts_with(nme::LOCAL_DUMMY_PREFIX)).unwrap_or(owner)
}
