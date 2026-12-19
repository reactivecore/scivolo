use super::walk::subtrees;
use crate::Lower;
use rustc_hash::FxHashMap;
use typer::tpd::{List, TNodeId, Tree};

/// The block or template each class definition of a unit is a statement of, the first in
/// `subtrees` order, found at first use.
#[derive(Default)]
pub struct Enclosing(Option<FxHashMap<TNodeId, TNodeId>>);

impl Enclosing {
    /// Finds the block or template of unit `root` that class definition `td` is a statement of.
    pub fn of(&mut self, l: &Lower, root: TNodeId, td: TNodeId) -> Option<TNodeId> {
        let has = |t: TNodeId| stats_of(l, t).is_some_and(|s| l.tpd.items(s).contains(&td));
        let found = self.0.get_or_insert_with(|| {
            let mut found = FxHashMap::default();
            for t in subtrees(l.tpd, root) {
                for &s in stats_of(l, t).map_or(&[][..], |s| l.tpd.items(s)) {
                    if matches!(l.tpd.tree(s), Tree::TypeDef { .. }) {
                        found.entry(s).or_insert(t);
                    }
                }
            }
            found
        });
        let known = found.get(&td).copied().filter(|&t| has(t));
        known.or_else(|| subtrees(l.tpd, root).into_iter().find(|&t| has(t)))
    }
}

/// The statements of `t` if a block or template.
pub fn stats_of(l: &Lower, t: TNodeId) -> Option<List> {
    match *l.tpd.tree(t) {
        Tree::Block { stats, .. } | Tree::Template { body: stats, .. } => Some(stats),
        _ => None,
    }
}
