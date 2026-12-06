// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/util/SourceFile.scala
//! The library sources of the errors reported in inlined library code, and their lines.

use super::Inlining;
use crate::tpd::{TNodeId, Tpd};
use syntax::ast::Span;
use tasty::{SymbolId, Universe};

impl Inlining<'_> {
    /// Notes `def` as a library inline method whose body is being expanded, if it is one, and
    /// returns how many were noted before, to truncate to after the expansion.
    pub fn enter_library_body(&mut self, def: TNodeId) -> usize {
        let before = self.expanding.len();
        if let Some(meth) = self.tpd.sym(def).filter(|_| self.tpd.span(def).is_in_other_source()) {
            self.expanding.push((meth, def));
        }
        before
    }

    /// Records the library inline method whose source holds `at`, the span of an error reported
    /// in inlined code: the one being expanded whose definition has a tree at `at`, `None` if
    /// definitions in several sources have one; nothing if none has.
    pub fn note_error_source(&mut self, at: Span) {
        if !at.is_in_other_source() || at.is_inlined_call() {
            return;
        }
        let mut holders = self.expanding.iter().filter(|&&(_, def)| has_tree_at(self.tpd, def, at));
        let Some(&(meth, _)) = holders.next() else { return };
        let file = self.u.symbol(meth).tree.map(|(file, _)| file);
        let one = file.is_some() && holders.all(|&(m, _)| self.u.symbol(m).tree.map(|(f, _)| f) == file);
        self.error_sources.push((at, one.then_some(meth)));
    }
}

/// Whether `t` or a tree inside it is at `at`.
fn has_tree_at(tpd: &Tpd, t: TNodeId, at: Span) -> bool {
    let mut todo = vec![t];
    while let Some(t) = todo.pop() {
        if tpd.span(t) == at {
            return true;
        }
        todo.extend(tpd.children(t));
    }
    false
}

/// Determines the line and the column of the point of `at` in the source of library method
/// `meth` as dotty does for a source that is not on disk: an empty line, the column by the line
/// sizes its TASTy file records (dotty's `SourceFile.setLineIndicesFromLineSizes`); `None` without
/// those sizes or for a source found at its recorded path.
pub fn library_line(u: &Universe, meth: SymbolId, at: Span) -> Option<(String, usize)> {
    let (file, _) = u.symbol(meth).tree?;
    let (path, sizes) = u.file_source(file)?;
    if std::path::Path::new(&path).exists() {
        return None;
    }
    let mut starts = vec![0usize];
    for (i, &size) in sizes.iter().enumerate() {
        let newline = usize::from(i + 1 < sizes.len());
        starts.push(starts[i] + size as usize + newline);
    }
    let point = at.in_own_source().point() as usize;
    let mut line = starts.iter().rposition(|&start| start <= point)?;
    if point >= *starts.last()? {
        line = line.checked_sub(1)?;
    }
    Some((String::new(), point - starts[line]))
}
