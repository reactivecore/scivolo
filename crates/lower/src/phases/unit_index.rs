//! The trees of a unit the synthetic members look up by symbol, found in one walk per pass.

use super::walk::{class_defs, is_class_def, subtrees};
use rustc_hash::FxHashMap;
use tasty::SymbolId;
use typer::tpd::{List, TNodeId, Tpd, Tree};

/// The blocks and class definitions of a unit, as `synthetic::add_all` finds them before it adds
/// members, which define no classes.
pub struct UnitIndex {
    /// The statements of the first block, outer blocks first, that defines each local class.
    blocks: FxHashMap<SymbolId, List>,
    /// The start and symbol of each class definition, outer classes first.
    classes: Vec<(u32, SymbolId)>,
}

impl UnitIndex {
    /// Indexes the blocks and class definitions of unit `root`.
    pub fn new(tpd: &Tpd, root: TNodeId) -> Self {
        let mut blocks = FxHashMap::default();
        for t in subtrees(tpd, root) {
            let Tree::Block { stats, .. } = *tpd.tree(t) else { continue };
            let classes = tpd.items(stats).iter().filter(|&&s| is_class_def(tpd, s));
            for class in classes.filter_map(|&s| tpd.sym(s)) {
                blocks.entry(class).or_insert(stats);
            }
        }
        let classes =
            class_defs(tpd, root).into_iter().filter_map(|td| Some((tpd.span(td).start(), tpd.sym(td)?)));
        UnitIndex { blocks, classes: classes.collect() }
    }

    /// The statements of the block that defines local class `class`.
    pub fn block_of(&self, class: SymbolId) -> Option<List> {
        self.blocks.get(&class).copied()
    }

    /// The start and symbol of each class definition of the unit, outer classes first.
    pub fn classes(&self) -> &[(u32, SymbolId)] {
        &self.classes
    }
}
