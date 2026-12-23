// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala

use super::Unpickler;
use crate::tpd::TNodeId;
use rustc_hash::FxHashSet;
use syntax::ast::Span;
use tasty::NodeId;

impl Unpickler<'_> {
    /// Gives `t`, read from `id`, the span pickled for `id`, else the one it has, else the
    /// envelope of its children's (dotty's `setSpan` over `Positioned.envelope`); a span in
    /// another source unless a whole file is read and the tree lies in the file's source.
    pub fn positioned(&mut self, id: NodeId, t: TNodeId) -> TNodeId {
        let addr = self.ast().node(id).addr;
        let own = self.stubs.is_some() && !self.foreign.contains(&addr);
        let pickled = self.u.body_info(self.file).ok().and_then(|i| i.span(addr)).map(|s| {
            let span = match s.point {
                Some(p) => Span::new(s.start, s.end, p),
                None => Span::synthetic(s.start, s.end),
            };
            if own { span } else { span.in_other_source() }
        });
        let envelope = self.tpd.envelope(t, Span::NONE);
        let span = match pickled {
            Some(s) => s,
            None if self.tpd.span(t).exists() => return t,
            None => envelope,
        };
        self.tpd.get_mut(t).span = span;
        t
    }

    /// Lists the addresses of the trees of the file that lie in another source than its root
    /// tree's: those in a tree that changes the source, up to a tree that changes it back
    /// (dotty's `sourceChangeContext`, which reads a tree in the source its address records).
    pub fn foreign_trees(&self) -> FxHashSet<u32> {
        let Ok(info) = self.u.body_info(self.file) else { return FxHashSet::default() };
        let ast = self.ast();
        let source_of = |id: NodeId| info.source_change(ast.node(id).addr);
        let Some(root) = ast.roots().first().and_then(|&r| source_of(r)) else { return FxHashSet::default() };
        let mut foreign = FxHashSet::default();
        let mut todo: Vec<(NodeId, u32)> = ast.roots().iter().map(|&r| (r, root)).collect();
        while let Some((id, outer)) = todo.pop() {
            let source = source_of(id).unwrap_or(outer);
            if source != root {
                foreign.insert(ast.node(id).addr);
            }
            todo.extend(ast.kids(id).iter().map(|&k| (k, source)));
        }
        foreign
    }
}
