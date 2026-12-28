// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/quoted/QuoteUtils.scala
//! Trees a macro uses in several places of its result, or takes out of another definition.

use super::changed_owners::is_kept_call;
use super::macro_definitions::is_definition;
use super::{Inlining, Unsupported};
use crate::tpd::{TNodeId, Tree as T, try_map_children};
use rustc_hash::FxHashSet;
use tasty::SymbolId;

impl Inlining<'_> {
    /// Gives each block, inlined call and case of macro result `t`, owned by `owner`, that defines
    /// a symbol defined before it, or one of a definition that is not around it, symbols of its
    /// own, as dotty's `changeOwnerOfTree` copies each place a macro uses a tree in. The latter is
    /// the `a` of `val v = { val a = t(6); a + a }` where a macro uses `v.underlyingArgument`.
    pub fn separate_repeated_definitions(
        &mut self,
        t: TNodeId,
        owner: SymbolId,
    ) -> Result<TNodeId, Unsupported> {
        let mut around: Vec<SymbolId> =
            std::iter::successors(Some(owner), |&o| self.u.symbol(o).owner).collect();
        around.reverse();
        let symbols = self.symbols_defined_in(t);
        let defined: FxHashSet<SymbolId> = symbols.iter().copied().collect();
        let repeated = defined.len() < symbols.len();
        let mut taken = symbols.iter().filter_map(|&s| self.taken_from(s, &around));
        if !repeated && taken.all(|o| defined.contains(&o)) {
            return Ok(t);
        }
        self.separated(t, &mut around, &mut FxHashSet::default())
    }

    /// Separates the definitions in `t`, which the definitions `around` enclose, outermost first,
    /// from those `defined` before it.
    fn separated(
        &mut self,
        t: TNodeId,
        around: &mut Vec<SymbolId>,
        defined: &mut FxHashSet<SymbolId>,
    ) -> Result<TNodeId, Unsupported> {
        let mut t = t;
        let symbols = self.scope_symbols(t);
        let taken = symbols.iter().any(|&s| self.taken_from(s, around).is_some());
        if taken || symbols.iter().any(|s| defined.contains(s)) {
            t = self.fresh_copy(t)?;
        }
        if taken {
            self.reown(t, *around.last().expect("the owner of the result"));
        }
        defined.extend(self.scope_symbols(t));

        let tree = self.tpd.tree(t).clone();
        let outer = around.len();
        let owner = *around.last().expect("the owner of the result");
        let owners: Vec<(TNodeId, SymbolId)> = self.tpd.owned_children(t, owner).collect();
        around.extend(self.tpd.sym(t).filter(|_| is_definition(&tree)));
        let separated = try_map_children(self, t, &mut |i, c| {
            if is_kept_call(&tree, c) {
                return Ok(c);
            }
            let inner = owners.iter().find(|&&(o, _)| o == c).map(|&(_, inner)| inner);
            let nesting = around.len();
            around.extend(inner.filter(|inner| around.last() != Some(inner)));
            let separated = i.separated(c, around, defined);
            around.truncate(nesting);
            separated
        });
        around.truncate(outer);
        separated?;
        Ok(t)
    }

    /// Finds the definition that owns `s`, if it has a tree and is not one of those `around` it.
    fn taken_from(&mut self, s: SymbolId, around: &[SymbolId]) -> Option<SymbolId> {
        let owner = self.u.owner_past_dummy(s)?;
        let term = self.u.symbol(owner).kind.is_term();
        (term && !around.contains(&owner) && !self.tpd.definitions(owner).is_empty()).then_some(owner)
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
