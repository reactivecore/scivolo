// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//   compiler/src/dotty/tools/dotc/util/SourceFile.scala
//! The positions of quotes written in a library, whose source may be missing.

use super::{Answer, Fallible, unsupported};
use crate::host::Host;
use typer::Refusal;
use typer::tpd::TNodeId;

/// The refusal of a position in no source of the run and no quote of one source.
const OUTSIDE: Refusal = Refusal::gap("a position outside the sources of the unit");

impl Host {
    /// Answers the position of `t` in a library's source if `t` is the tree of a quote pickled
    /// there: a number past those of the run's sources, and the offsets the quote records.
    /// Refuses a tree inside a quote and a quote with trees of several sources.
    pub fn quote_pos(&self, t: TNodeId) -> Answer {
        let span = self.tpd.span(t);
        let file = *self.made.quote_files.get(&t).filter(|_| span.exists()).ok_or(OUTSIDE)?;
        self.u.only_source(file).ok_or(OUTSIDE)?;
        let span = span.without_inlined_call().in_own_source();
        let number = self.sources.len() as u32 + file.0;
        Ok((vec![number as i32, span.start() as i32, span.end() as i32], None))
    }

    /// The lines and columns of offsets `start` and `end` of the library source with number
    /// `file`, by the line sizes its quote records, and the code between them, none if the source
    /// is missing or shorter.
    pub fn quote_position(&self, file: i32, start: u32, end: u32) -> Answer {
        let (path, sizes) = self.library_source(file)?;
        let mut line_starts = vec![0];
        for size in sizes {
            line_starts.push(line_starts[line_starts.len() - 1] + size + 1);
        }
        let at = |o: u32| {
            let line = line_starts.partition_point(|&s| s <= o) - 1;
            [line as i32, (o - line_starts[line]) as i32]
        };
        let text: Vec<u16> = std::fs::read_to_string(path).unwrap_or_default().encode_utf16().collect();
        let code = text.get(start as usize..end as usize).map(<[u16]>::to_vec);
        Ok(([at(start), at(end)].concat(), code))
    }

    /// The path and the sizes of the lines of the library source with number `file`, refused for a
    /// number `quote_pos` gave no quote.
    fn library_source(&self, file: i32) -> Fallible<(String, Vec<u32>)> {
        let number = usize::try_from(file).ok().and_then(|f| f.checked_sub(self.sources.len()));
        let quoted = self.made.quote_files.values().find(|f| number == Some(f.0 as usize));
        match quoted.and_then(|&f| self.u.only_source(f)) {
            Some(source) => Ok(source),
            None => unsupported("a position in no source file"),
        }
    }
}
