use crate::tpd::{TNodeId, Tpd, Tree};
use rustc_hash::FxHashMap;
use tasty::SymbolId;

/// Collects the start of each primary constructor's span in the trees under `t`: its parameter
/// clauses' if written, else its template's (dotty's `sym.span.start` of a constructor).
pub fn constructor_starts(tpd: &Tpd, t: TNodeId) -> FxHashMap<SymbolId, u32> {
    let mut out = FxHashMap::default();
    let mut todo = vec![t];
    while let Some(t) = todo.pop() {
        if let Tree::Template { constr, .. } = *tpd.tree(t)
            && let Some(ctor) = tpd.sym(constr)
            && let span = tpd.span(constr)
            && span.exists()
            && !span.is_in_other_source()
        {
            out.insert(ctor, span.start());
        }
        todo.extend(tpd.children(t));
    }
    out
}
