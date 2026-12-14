// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/quoted/QuoteUtils.scala
//! Trees a macro uses in several places of its result.

use super::changed_owners::is_kept_call;
use super::macro_definitions::is_definition;
use super::{Inlining, Unsupported};
use crate::tpd::{TNodeId, Tree as T, try_map_children};
use rustc_hash::FxHashSet;
use tasty::SymbolId;

impl Inlining<'_> {
    /// Gives each block, inlined call and case of macro result `t`, owned by `owner`, that defines
    /// a symbol defined before it symbols of its own, as dotty's `changeOwnerOfTree` copies each
    /// place a macro uses a tree in.
    pub fn separate_repeated_definitions(
        &mut self,
        t: TNodeId,
        owner: SymbolId,
    ) -> Result<TNodeId, Unsupported> {
        let mut seen = FxHashSet::default();
        if self.symbols_defined_in(t).into_iter().all(|s| seen.insert(s)) {
            return Ok(t);
        }
        self.separated(t, owner, &mut FxHashSet::default())
    }

    fn separated(
        &mut self,
        t: TNodeId,
        owner: SymbolId,
        defined: &mut FxHashSet<SymbolId>,
    ) -> Result<TNodeId, Unsupported> {
        let mut t = t;
        if self.scope_symbols(t).iter().any(|s| defined.contains(s)) {
            t = self.fresh_copy(t)?;
            self.reown(t, owner);
        }
        defined.extend(self.scope_symbols(t));

        let tree = self.tpd.tree(t).clone();
        let inner = self.tpd.sym(t).filter(|_| is_definition(&tree)).unwrap_or(owner);
        try_map_children(self, t, &mut |i, c| match is_kept_call(&tree, c) {
            true => Ok(c),
            false => i.separated(c, inner, defined),
        })?;
        Ok(t)
    }

    /// The symbols block, inlined call or case `t` defines for the trees in it, none if it is
    /// another tree.
    fn scope_symbols(&self, t: TNodeId) -> Vec<SymbolId> {
        match *self.tpd.tree(t) {
            T::Block { stats: defs, .. } | T::Inlined { bindings: defs, .. } => {
                let defs = self.tpd.items(defs).iter().filter(|&&s| is_definition(self.tpd.tree(s)));
                defs.filter_map(|&s| self.tpd.sym(s)).collect()
            }
            T::CaseDef { pat, .. } => self.symbols_defined_in(pat),
            _ => Vec::new(),
        }
    }
}
