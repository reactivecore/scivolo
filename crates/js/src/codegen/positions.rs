// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSPositions.scala
//! The IR positions of spans (dotty's `JSPositions`).

use super::Gen;
use sjsir::Position;
use std::sync::Arc;
use syntax::ast::Span;
use typer::tpd::TNodeId;

/// Quotes the characters a URI path may not hold, as `java.net.URI` does.
fn uri_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        let quoted = c.is_ascii() && (c.is_ascii_control() || " \"#%<>?[\\]^`{|}".contains(c));
        match quoted {
            true => out.push_str(&format!("%{:02X}", c as u32)),
            false => out.push(c),
        }
    }
    out
}

impl Gen<'_, '_> {
    /// Converts `span` to an IR position at its point: absent for no span, read against the
    /// file of the current class for a span in another source (dotty's `span2irPos`).
    pub fn pos(&mut self, span: Span) -> Position {
        if !span.exists() {
            return Position::none();
        }
        let span = span.without_inlined_call();
        let (index, at) = match span.is_in_other_source() {
            true => (self.file, span.in_own_source().point()),
            false => {
                let index = self.l.sources.index(span.point());
                (index, self.l.sources.locate(span.point()).1)
            }
        };
        let file = self.l.sources.files()[index].1;
        let source = self.sources[index].get_or_insert_with(|| {
            let name = &file.name;
            Arc::from(if name.starts_with('/') { format!("file:{}", uri_path(name)) } else { uri_path(name) })
        });
        Position::new(source.clone(), file.offset_to_line(at) as i32, file.column(at) as i32)
    }

    /// Converts the span of tree `t` to an IR position at its offset in its file but read
    /// against the file of the current class (dotty's `span2irPos` of a symbol's bare span).
    pub fn bare_span_pos(&mut self, t: TNodeId) -> Position {
        let span = self.l.tpd.span(t).without_inlined_call();
        if !span.exists() || span.is_in_other_source() || self.l.sources.index(span.point()) == self.file {
            return self.pos(span);
        }
        let at = self.l.sources.locate(span.point()).1;
        self.pos(Span::at(at).in_other_source())
    }

    /// Converts the span of tree `t` to an IR position.
    pub fn pos_of(&mut self, t: TNodeId) -> Position {
        let span = self.l.tpd.span(t);
        self.pos(span)
    }
}
