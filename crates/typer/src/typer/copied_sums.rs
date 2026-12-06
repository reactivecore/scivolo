use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::FxHashMap;
use syntax::ast::Span;

impl Typer<'_> {
    /// Checks the sum mirrors of sealed classes inlined calls copied against `root`, the unit's
    /// tree with its inline calls expanded: each child of the class is defined there, one after
    /// the other, as the lowering orders them for `ordinal`; `Err` with the span of the first
    /// mirror whose class lost a child to an inline `if` or `match`, or whose children are out of
    /// order.
    pub fn check_copied_sums(&mut self, root: TNodeId) -> Result<(), Span> {
        let sums = std::mem::take(&mut self.syms.copied_sums);
        if sums.is_empty() {
            return Ok(());
        }
        let mut starts = FxHashMap::default();
        for t in self.tpd.subtrees(root) {
            if let (T::TypeDef { .. }, Some(s)) = (self.tpd.tree(t), self.tpd.sym(t)) {
                starts.entry(s).or_insert(self.tpd.span(t).start());
            }
        }

        for (class, at) in sums {
            let children = self.sealed_children(class).map_err(|_| at)?;
            let mut last = None;
            for c in children {
                let start = starts.get(&self.u.module_class(c).unwrap_or(c)).copied();
                if start.is_none() || start <= last {
                    return Err(at);
                }
                last = start;
            }
        }
        Ok(())
    }
}
