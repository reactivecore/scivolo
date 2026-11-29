// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala

use super::Unpickler;
use crate::tpd::TNodeId;
use syntax::ast::Span;
use tasty::NodeId;

impl Unpickler<'_> {
    /// Gives `t`, read from `id`, the span pickled for `id`, else the one it has, else the
    /// envelope of its children's (dotty's `setSpan` over `Positioned.envelope`); a span in
    /// another source unless a whole file is read.
    pub fn positioned(&mut self, id: NodeId, t: TNodeId) -> TNodeId {
        let addr = self.ast().node(id).addr;
        let whole_file = self.stubs.is_some();
        let pickled = self.u.body_info(self.file).ok().and_then(|i| i.span(addr)).map(|s| {
            let span = match s.point {
                Some(p) => Span::new(s.start, s.end, p),
                None => Span::synthetic(s.start, s.end),
            };
            if whole_file { span } else { span.in_other_source() }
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
}
