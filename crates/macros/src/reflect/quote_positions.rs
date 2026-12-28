// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//   compiler/src/dotty/tools/dotc/util/SourceFile.scala
//! The positions of quotes written in a library, whose source may be missing.

use super::{Answer, Fallible, unsupported};
use crate::host::Host;
use syntax::ast::Span;
use tasty::FileId;
use typer::Refusal;
use typer::inlining::FilledHole;
use typer::tpd::TNodeId;

/// The refusal of a position in no source of the run and no quote of one source.
const OUTSIDE: Refusal = Refusal::gap("a position outside the sources of the unit");

impl Host {
    /// Answers the position of `span`, a part of the span of `t`, in a library's source if `t` is
    /// the tree of a quote pickled there or a tree inside it, code of the macro's argument that
    /// an inline method of the library gave, or a tree made at an expansion in the quote of another
    /// macro: a number past those of the run's sources, and the offsets the TASTy file records.
    /// Refuses another tree and a file with trees of several sources.
    pub fn quote_pos(&self, t: TNodeId, span: Span) -> Answer {
        let (file, span) = match self.made.at_holes.get(&t) {
            Some(&at_hole) => at_hole.ok_or(OUTSIDE)?,
            None => {
                let quoted = || self.tpd.quote_source(t);
                let inlined = || self.made.inlined_files.get(&t).copied();
                let made = || self.typer.expansion_file.filter(|_| span == self.expansion);
                let file = self.quote_file(t).or_else(quoted).or_else(inlined).or_else(made);
                (file.ok_or(OUTSIDE)?, span)
            }
        };
        self.library_pos(file, span)
    }

    /// Answers the position of `span` in the only source of TASTy file `file` of the class path.
    pub fn library_pos(&self, file: FileId, span: Span) -> Answer {
        if !span.exists() {
            return Err(OUTSIDE);
        }
        self.u.only_source(file).ok_or(OUTSIDE)?;
        let span = span.without_inlined_call().in_own_source();
        let number = self.sources.len() as u32 + file.0;
        Ok((vec![number as i32, span.start() as i32, span.end() as i32, span.point() as i32], None))
    }

    /// Determines whether `t` has a position in a library's source, as `quote_pos` gives it.
    pub fn is_of_library(&self, t: TNodeId) -> bool {
        self.tpd.span(t).without_inlined_call().is_in_other_source()
            && (self.made.at_holes.contains_key(&t) || self.quote_file(t).is_some())
    }

    /// Notes quote `root`'s file for `filled`, its copy with its holes filled, and for the
    /// copies of the quotes in `fillings`, its filled holes, also inside a filling; places the
    /// copy of a filling at its hole as `hole_position` does.
    pub fn note_filled(&mut self, root: TNodeId, filled: TNodeId, fillings: Vec<FilledHole>) {
        self.made.fillings.extend(fillings.iter().map(|f| f.copy));
        if let Some(&file) = self.made.quote_files.get(&root) {
            self.note_quote(filled, file);
        }

        for f in fillings {
            let own = self.made.quote_files.get(&f.filling).copied();
            if let Some(&outer) = self.made.quote_files.get(&f.quote)
                && let Some(at_hole) = self.hole_position(outer, own)
            {
                self.made.at_holes.insert(f.copy, at_hole.then_some((outer, f.hole)));
            }
            self.note_copied(f.filling, f.copy);
        }
    }

    /// Notes for `copy`, a copy of `original` of the same shape, the quote files, fillings and
    /// positions at holes of `original`'s trees, so that the copy keeps their positions as dotty's
    /// copies keep their source.
    pub fn note_copied(&mut self, original: TNodeId, copy: TNodeId) {
        if original == copy {
            return;
        }
        let mut quotes: Vec<(TNodeId, FileId)> =
            self.quote_file(original).map(|file| (copy, file)).into_iter().collect();
        let mut todo = vec![(original, copy)];
        while let Some((o, c)) = todo.pop() {
            if let Some(&file) = self.made.quote_files.get(&o).filter(|_| c != copy) {
                quotes.push((c, file));
            }
            if self.made.fillings.contains(&o) {
                self.made.fillings.insert(c);
            }
            if let Some(&at_hole) = self.made.at_holes.get(&o) {
                self.made.at_holes.insert(c, at_hole);
            }
            if self.made.checked_trees.contains(&o) {
                self.made.checked_trees.insert(c);
            }
            if let Some(&file) = self.made.inlined_files.get(&o) {
                self.made.inlined_files.insert(c, file);
            }
            let (from, to) = (self.tpd.children(o), self.tpd.children(c));
            if from.len() == to.len() {
                todo.extend(from.into_iter().zip(to));
            }
        }
        self.made.quote_files.extend(quotes.iter().copied());
        quotes.into_iter().for_each(|(quote, file)| self.note_quote(quote, file));
    }

    /// Whether the copy of a tree filling a hole of a quote of file `outer` is placed at the hole,
    /// in `outer`'s source, as dotty's `spliceTerms` places a filling of another source; none for
    /// a quote of `own` file with `outer`'s source, which keeps its own position; `Some(false)`
    /// refuses a filling of an unknown source.
    fn hole_position(&self, outer: FileId, own: Option<FileId>) -> Option<bool> {
        let Some(own) = own else { return Some(true) };
        let path = |f: FileId| self.u.only_source(f).map(|(path, _)| path);
        match (path(outer), path(own)) {
            (Some(o), Some(p)) if o == p => None,
            (Some(_), Some(_)) => Some(true),
            _ => Some(false),
        }
    }

    /// The lines and columns of offsets `start` and `end` of the library source with number
    /// `file`, by the line sizes its quote records, and the code between them, none if the source
    /// is missing or shorter; an offset past the end lies on the last line (dotty's
    /// `setLineIndicesFromLineSizes` and `offsetToLine`).
    pub fn quote_position(&self, file: i32, start: u32, end: u32) -> Answer {
        let (path, sizes) = self.library_source(file)?;
        let mut line_starts = vec![0];
        for (i, size) in sizes.iter().enumerate() {
            let newline = u32::from(i + 1 < sizes.len());
            line_starts.push(line_starts[i] + size + newline);
        }
        let length = line_starts[line_starts.len() - 1];
        let at = |o: u32| {
            let past_end = usize::from(o >= length);
            let line = (line_starts.partition_point(|&s| s <= o) - 1).saturating_sub(past_end);
            [line as i32, (o - line_starts[line]) as i32]
        };
        let text: Vec<u16> = std::fs::read_to_string(path).unwrap_or_default().encode_utf16().collect();
        let code = text.get(start as usize..end as usize).map(<[u16]>::to_vec);
        Ok(([at(start), at(end)].concat(), code))
    }

    /// The path and the sizes of the lines of the library source with number `file`, refused for a
    /// number neither `quote_pos` nor `symbol_pos` gave.
    pub fn library_source(&self, file: i32) -> Fallible<(String, Vec<u32>)> {
        let number = usize::try_from(file).ok().and_then(|f| f.checked_sub(self.sources.len()));
        let of_number = |f: &&FileId| number == Some(f.0 as usize);
        let source = match self.made.symbol_files.iter().find(of_number) {
            Some(&f) => self.u.file_source(f),
            None => {
                let made = self.made.quote_files.values().chain(self.made.inlined_files.values());
                made.chain(self.tpd.quote_files()).find(of_number).and_then(|&f| self.u.only_source(f))
            }
        };
        match source {
            Some(source) => Ok(source),
            None => unsupported("a position in no source file"),
        }
    }
}
