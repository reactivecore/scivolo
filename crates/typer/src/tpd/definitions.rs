//! The trees that define each symbol, indexed as macros ask for them.

use super::{TNodeId, Tpd, Tree as T};
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::SymbolId;

/// The definitions among the trees seen so far by symbol; a tree changed since may be none any more.
#[derive(Clone, Default)]
pub struct Definitions {
    by_symbol: FxHashMap<SymbolId, Vec<TNodeId>>,
    /// How many trees were looked at.
    seen: usize,
    /// The trees looked at that may have changed since.
    changed: Vec<TNodeId>,
    /// The symbols without the definition tree dotty's `Symbol.defTree` is.
    forgotten: FxHashSet<SymbolId>,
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

    /// Notes that the symbols defined in `t`, a copy of an inline argument or binding in the place
    /// of a reference, do not keep their definition trees: dotty copies it with fresh symbols and
    /// does not type the copy again (`Inliner.integrate`).
    pub fn forget_definitions(&mut self, t: TNodeId) {
        let defined = self.symbols_defined_in(t);
        self.definitions.forgotten.extend(defined);
    }

    /// Notes that the symbols defined in `t`, a macro's result typed again, keep their definition
    /// trees (dotty's `InlineTyper.typedUnadapted`).
    pub fn keep_definitions(&mut self, t: TNodeId) {
        for s in self.symbols_defined_in(t) {
            self.definitions.forgotten.remove(&s);
        }
    }

    /// Whether `s` keeps its definition tree, unless `forget_definitions` noted that it does not.
    pub fn keeps_definition(&self, s: SymbolId) -> bool {
        !self.definitions.forgotten.contains(&s)
    }

    /// Lists the symbols the definitions in `t` define, outside the calls `Inlined` trees keep.
    pub fn symbols_defined_in(&self, t: TNodeId) -> Vec<SymbolId> {
        let (mut todo, mut defined) = (vec![t], Vec::new());
        while let Some(t) = todo.pop() {
            defined.extend(self.defined(t));
            let call = if let T::Inlined { call, .. } = *self.tree(t) { call } else { None };
            todo.extend(self.children(t).into_iter().filter(|&c| Some(c) != call));
        }
        defined
    }

    /// The symbol tree `t` defines, if it is a definition.
    fn defined(&self, t: TNodeId) -> Option<SymbolId> {
        let definition =
            matches!(self.tree(t), T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. } | T::Bind { .. });
        self.sym(t).filter(|_| definition)
    }
}
