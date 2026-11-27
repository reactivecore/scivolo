//! The symbol arena of a universe, shared with its forks (ADR 0147): a fork's new symbols get
//! ids above the base's, and its first change to a base symbol copies the base.

use super::{Symbol, SymbolId};
use crate::shared::Shared;

/// The symbols of a universe by id.
#[derive(Default)]
pub struct Symbols {
    table: Shared<Vec<Symbol>>,
}

impl Symbols {
    /// The symbol `id`.
    #[inline]
    pub fn get(&self, id: SymbolId) -> &Symbol {
        self.table.get(id.0, |symbols, i| &symbols[i as usize])
    }

    /// Returns symbol `id` to change.
    #[inline]
    pub fn get_mut(&mut self, id: SymbolId) -> &mut Symbol {
        self.table.get_mut(id.0, |symbols, i| &mut symbols[i as usize])
    }

    /// Adds `symbol` and returns its id.
    #[inline]
    pub fn push(&mut self, symbol: Symbol) -> SymbolId {
        let id = self.next_id();
        self.table.top().push(symbol);
        id
    }

    /// The id the next symbol gets.
    #[inline]
    pub fn next_id(&self) -> SymbolId {
        SymbolId(self.table.next_id())
    }

    /// Returns a fork that sees the symbols so far and keeps its new and changed ones.
    #[cfg_attr(not(test), expect(dead_code, reason = "no stage forks the universe yet"))]
    pub fn fork(&self) -> Symbols {
        Symbols { table: self.table.fork() }
    }
}

#[cfg(test)]
mod tests {
    use super::Symbols;
    use crate::{Flags, Kind, Symbol, SymbolId};

    fn synthetic(name: &str, kind: Kind, owner: Option<SymbolId>) -> Symbol {
        let decls = Vec::new();
        let (target, is_extern, derived, tree) = (None, false, false, None);
        Symbol {
            name: name.into(),
            kind,
            owner,
            flags: Flags::default(),
            target,
            is_extern,
            derived,
            decls,
            tree,
        }
    }

    #[test]
    fn a_fork_sees_the_base_and_keeps_its_symbols_and_changes() {
        let mut base = Symbols::default();
        let a = base.push(synthetic("a", Kind::Class, None));
        let b = base.push(synthetic("b", Kind::Val, Some(a)));
        base.get_mut(a).decls.push(b);
        let mut fork = base.fork();
        let c = fork.push(synthetic("c", Kind::Val, Some(a)));
        fork.get_mut(a).decls.push(c);
        fork.get_mut(b).name.push('!');
        assert_eq!((fork.get(a).decls.as_slice(), fork.get(b).name.as_str()), (&[b, c][..], "b!"));
        assert_eq!(c, SymbolId(2));

        let mut other = base.fork();
        assert_eq!((other.get(a).decls.as_slice(), other.get(b).name.as_str()), (&[b][..], "b"));
        drop(fork);
        assert_eq!((base.get(a).decls.as_slice(), base.get(b).name.as_str()), (&[b][..], "b"));
        assert_eq!((base.next_id(), other.push(synthetic("d", Kind::Val, None))), (SymbolId(2), SymbolId(2)));
    }

    #[test]
    fn the_base_changes_its_symbols_while_a_fork_keeps_the_old_ones() {
        let mut base = Symbols::default();
        let a = base.push(synthetic("a", Kind::Class, None));
        let fork = base.fork();
        base.get_mut(a).name.push('!');
        let b = base.push(synthetic("b", Kind::Val, Some(a)));
        assert_eq!((fork.get(a).name.as_str(), fork.next_id()), ("a", SymbolId(1)));
        drop(fork);

        base.get_mut(a).name.push('?');
        assert_eq!((base.get(a).name.as_str(), base.get(b).name.as_str()), ("a!?", "b"));
        assert_eq!(base.next_id(), SymbolId(2));
    }
}
