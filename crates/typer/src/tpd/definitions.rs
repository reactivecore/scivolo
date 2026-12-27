//! The trees that define each symbol, indexed as macros ask for them.

use super::{TNodeId, Tpd, Tree as T};
use rustc_hash::FxHashMap;
use tasty::SymbolId;

/// The definitions among the trees seen so far by symbol; a tree changed since may be none any more.
#[derive(Clone, Default)]
pub struct Definitions {
    by_symbol: FxHashMap<SymbolId, Vec<TNodeId>>,
    /// How many trees were looked at.
    seen: usize,
    /// The trees looked at that may have changed since.
    changed: Vec<TNodeId>,
}

impl Definitions {
    /// Notes that tree `t` may change.
    #[inline]
    pub fn note_change(&mut self, t: TNodeId) {
        if t.index() < self.seen {
            self.changed.push(t);
        }
    }
}

impl Tpd {
    /// Finds the trees that define `s`, a value, method, type, class or pattern variable, in the
    /// order they were made.
    pub fn definitions(&mut self, s: SymbolId) -> Vec<TNodeId> {
        let mut changed = std::mem::take(&mut self.definitions.changed);
        changed.extend((self.definitions.seen..self.len()).map(TNodeId::new));
        self.definitions.seen = self.len();
        for t in changed {
            if let Some(defined) = self.defined(t) {
                let trees = self.definitions.by_symbol.entry(defined).or_default();
                if !trees.contains(&t) {
                    trees.push(t);
                }
            }
        }

        let trees = self.definitions.by_symbol.get(&s).into_iter().flatten().copied();
        let mut found: Vec<TNodeId> = trees.filter(|&t| self.defined(t) == Some(s)).collect();
        found.sort_unstable_by_key(|t| t.index());
        found
    }

    /// The symbol tree `t` defines, if it is a definition.
    fn defined(&self, t: TNodeId) -> Option<SymbolId> {
        let definition =
            matches!(self.tree(t), T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. } | T::Bind { .. });
        self.sym(t).filter(|_| definition)
    }
}
