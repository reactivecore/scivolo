use crate::Lower;
use rustc_hash::FxHashMap;
use typer::tpd::{TNodeId, Tree};

/// Numbers the method and class definitions of unit `root` in the order of the trees, each
/// before the definitions in it.
pub fn tree_order(l: &Lower, root: TNodeId) -> FxHashMap<TNodeId, u32> {
    let (mut order, mut todo, mut kids) = (FxHashMap::default(), vec![root], Vec::new());
    while let Some(t) = todo.pop() {
        if matches!(l.tpd.tree(t), Tree::DefDef { .. } | Tree::TypeDef { .. }) {
            let next = order.len() as u32;
            order.insert(t, next);
        }
        kids.clear();
        l.tpd.extend_traversed(t, &mut kids);
        todo.extend(kids.iter().rev());
    }
    order
}
