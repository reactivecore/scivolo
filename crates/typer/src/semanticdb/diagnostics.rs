// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/ExtractSemanticDB.scala
//   compiler/src/dotty/tools/dotc/semanticdb/DiagnosticOps.scala
//   compiler/src/dotty/tools/dotc/semanticdb/generated/Diagnostic.scala

//! The diagnostics of the SemanticDB documents (dotty's `AppendDiagnostics`).

use super::occurrences::Range;
use super::proto::Message;
use syntax::ast::Span;
use syntax::diag::{Diagnostic, Diagnostics, Level, Phase};
use syntax::source::{SourceFile, Sources};

/// The field numbers of `Diagnostic`.
mod field {
    pub const RANGE: u32 = 1;
    pub const SEVERITY: u32 = 2;
    pub const MESSAGE: u32 = 3;
}

/// The `Severity` of an error.
const ERROR: i32 = 1;

/// The `Severity` of a warning.
const WARNING: i32 = 2;

/// The `Severity` of an info.
const INFORMATION: i32 = 3;

/// Selects the diagnostics of the document of each of `sources`, in their order, among the
/// warnings `shown` of their run, as dotty's reporter shows them, with offsets in their file
/// (dotty's `AppendDiagnostics`): those that have a position in the file, newest first, without
/// those dotty reports in erasure or later, such as unchecked type tests.
pub fn by_source(shown: &Diagnostics, sources: &Sources) -> Vec<Vec<Diagnostic>> {
    let mut out = vec![Vec::new(); sources.files().len()];
    for d in shown.items.iter().rev().filter(|d| d.phase < Phase::Erasure) {
        let Some(point) = d.offset else { continue };
        let i = sources.index(point);
        let (base, file) = sources.files()[i];
        if d.start < base || d.end > base + file.len() {
            continue;
        }
        let mut moved = d.clone();
        moved.moved(|o| o.saturating_sub(base));
        out[i].push(moved);
    }
    out
}

/// Encodes diagnostic `d` of `source` as a `Diagnostic` message: its range from start to end,
/// its severity and its text (dotty's `toSemanticDiagnostic`).
pub fn message(d: &Diagnostic, source: &SourceFile) -> Message {
    let mut out = Message::default();
    out.message(field::RANGE, &Range::of(Span::new(d.start, d.end, d.start), source, 0).message());
    let severity = match d.level {
        Level::Error => ERROR,
        Level::Warning => WARNING,
        Level::Info => INFORMATION,
    };
    out.enumeration(field::SEVERITY, severity);
    out.string(field::MESSAGE, &d.message);
    out
}
