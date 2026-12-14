use crate::Lower;
use tasty::SymbolId;

/// Makes `new` the owner of each of `defined`, the definitions of a tree moved into method `new`,
/// that no other one of them owns; the `$lzyINIT` method of a lazy value among them counts as
/// one of them, as it owns the definitions of the value's right-hand side, and the local dummy of
/// a class among them, as it owns those of the class's statements.
pub fn reown_outermost(l: &mut Lower, defined: &[SymbolId], new: SymbolId) {
    let inits: Vec<SymbolId> =
        defined.iter().filter_map(|s| l.lazies.members.get(s).map(|m| m.init)).collect();
    for &sym in defined {
        let owner = l.u.symbol(sym).owner;
        let class = owner.and_then(|o| l.u.symbol(o).owner).filter(|&c| l.u.is_class(c));
        let inside = |o: &SymbolId| defined.contains(o) || inits.contains(o);
        if !owner.iter().chain(&class).any(inside) {
            l.u.set_owner(sym, new);
        }
    }
}
