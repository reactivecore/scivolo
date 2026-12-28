//! Projections outside a match reduced, with a reducer of their own.

use super::Reducer;
use crate::inlining::{Inlining, Unsupported};
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::SymbolId;

impl<'r, 'a> Reducer<'r, 'a> {
    /// Creates a reducer of a match or a projection owned by `owner`, without bindings.
    pub fn new(
        i: &'r mut Inlining<'a>,
        args: &'r FxHashMap<SymbolId, TNodeId>,
        owner: SymbolId,
        implicit: bool,
    ) -> Self {
        Reducer {
            i,
            args,
            owner,
            rhs_of: FxHashMap::default(),
            unusable: FxHashSet::default(),
            implicit,
            type_bindings: Vec::new(),
            undecided: false,
        }
    }
}

impl Inlining<'_> {
    /// Reduces `t`, owned by `owner`, if it selects a parameter of a new instance
    /// (`Reducer::reduce_projection`).
    pub fn reduced_projection(&mut self, t: TNodeId, owner: SymbolId) -> Result<TNodeId, Unsupported> {
        Reducer::new(self, &FxHashMap::default(), owner, false).reduce_projection(t)
    }

    /// Binding `b` of a call's argument, its right-hand side a reduced projection
    /// (`Reducer::normalize_binding`); a by-name one as it is.
    pub fn normalized_binding(&mut self, b: TNodeId) -> Result<TNodeId, Unsupported> {
        let (&T::ValDef { rhs: Some(rhs), .. }, Some(s)) = (self.tpd.tree(b), self.tpd.sym(b)) else {
            return Ok(b);
        };
        let args = FxHashMap::default();
        let mut r = Reducer::new(self, &args, s, false);
        let bound = r.normalize_binding(s, rhs)?;
        let kept = matches!(*self.tpd.tree(bound), T::ValDef { rhs: Some(r), .. } if r == rhs);
        Ok(if kept { b } else { bound })
    }
}
