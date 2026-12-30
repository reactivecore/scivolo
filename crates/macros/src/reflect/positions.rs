// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/quoted/MacroExpansion.scala
//   compiler/src/dotty/tools/dotc/transform/Splicer.scala
//! The positions of `quotes.reflect`: a position is the number of its source file and its start,
//! end and point in that file.

use super::{Answer, Fallible, Refusal, unsupported};
use crate::host::Host;
use syntax::ast::Span;
use syntax::source::{Offset, SourceFile, Sources};
use typer::tpd::{TNodeId, Tree as T};

/// The number of the source file of the code of `typeChecks`, past those of all others.
const CHECKED_CODE: i32 = i32::MAX;

/// A position as a macro gives it: the number of its source file and offsets in UTF-16 units.
#[derive(Clone, Copy)]
pub struct At {
    pub file: i32,
    pub start: i32,
    pub end: i32,
    pub point: i32,
}

impl At {
    /// Makes the span of these offsets converted by `offset`; refuses offsets out of order.
    pub fn span(self, offset: impl Fn(u32) -> Offset) -> Fallible<Span> {
        match [self.start, self.end, self.point].map(u32::try_from) {
            [Ok(start), Ok(end), Ok(point)] if start <= end => {
                Ok(Span::new(offset(start), offset(end), offset(point)))
            }
            _ => unsupported("a position with offsets out of order"),
        }
    }
}

impl Host {
    /// Answers `Position.ofMacroExpansion`, in the code of `typeChecks` for a call in it and in
    /// the source of a quote for an expansion only that quote is around.
    pub fn expansion_pos(&self) -> Answer {
        if let Some(file) = self.typer.expansion_file {
            return self.library_pos(file, self.expansion);
        }
        match self.typer.checked_code.is_some() && self.expansion.is_in_other_source() {
            true => self.checked_pos(self.expansion),
            false => self.located(self.expansion),
        }
    }

    /// Answers the position of `span` in the code of `typeChecks`.
    fn checked_pos(&self, span: Span) -> Answer {
        let code = self.source(CHECKED_CODE)?;
        Ok((at_numbers(CHECKED_CODE, (code, 0), span.without_inlined_call().in_own_source()), None))
    }

    pub fn pos(&self, t: TNodeId) -> Answer {
        self.pos_in(t, self.tpd.span(t))
    }

    /// Answers the position of `span`, a part of the span of `t`.
    pub fn pos_in(&self, t: TNodeId, span: Span) -> Answer {
        match span.without_inlined_call().is_in_other_source() {
            true if self.made.checked_trees.contains(&t) => self.checked_pos(span),
            true if self.made.args.is_root(t) && !self.expansion.is_in_other_source() => {
                Ok(self.argument_pos(span))
            }
            true => self.quote_pos(t, span),
            false => self.located(span),
        }
    }

    /// Gives the position of a macro argument with `span` in another source, the code of a quote or
    /// an inline method, as in `'{ Mac.of("abc".length) }`: its offsets there in the source of the
    /// outermost inline call, as dotty's `Splicer` wraps an argument in an `Inlined` tree of that
    /// source (`MacroExpansion.context`).
    fn argument_pos(&self, span: Span) -> (Vec<i32>, Option<Vec<u16>>) {
        let span = span.without_inlined_call().in_own_source();
        let offsets = [span.start(), span.end(), span.point()].map(|o| o as i32);
        ([&[self.expansion_file() as i32], &offsets[..]].concat(), None)
    }

    /// `TypeTree.of[T]` of `Type` number `n`: a type tree of its type, at the span of its type
    /// tree if the macro got it as an argument or a type quote.
    pub fn type_tree_of(&mut self, n: i32) -> Fallible<TNodeId> {
        let t = self.type_of(n as u32)?;
        let span = self.type_spans.get(&(n as u32)).copied().unwrap_or(Span::NONE);
        Ok(self.tpd.node(T::TypeTree { inferred: false }, span, Some(t), None))
    }

    /// `TypeRepr.asType` of type number `n`: its type under a number of its own, without the span
    /// of a type tree.
    pub fn as_type(&mut self, n: i32) -> Fallible<i32> {
        let t = self.type_shape_of(n as u32)?;
        Ok(self.add_type_apart(t) as i32)
    }

    /// `TypeRepr.of` of type number `n`: the number its type has without the span of a type tree.
    pub fn type_repr(&mut self, n: i32) -> Fallible<i32> {
        let t = self.type_shape_of(n as u32)?;
        Ok(self.add_type(t) as i32)
    }

    /// The lines and columns of offsets `start` and `end` of source file `file`, and the code
    /// between them.
    pub fn position(&self, file: i32, start: i32, end: i32) -> Answer {
        if start < 0 || end < start {
            return unsupported("a position with offsets out of order");
        }
        if self.source(file).is_err() {
            return self.quote_position(file, start as u32, end as u32);
        }
        let f = self.source(file)?;
        let byte = |units: i32| f.advance_utf16(0, units as usize);
        let at = |units: i32| {
            let line = f.offset_to_line(byte(units));
            [f.shown_line(byte(units)) as i32, units - utf16(f, f.line_to_offset(line))]
        };
        let code = f.text.get(byte(start) as usize..byte(end) as usize).map(|c| c.encode_utf16().collect());
        Ok(([at(start), at(end)].concat(), code))
    }

    /// `SourceFile.path` of source file number `file`: a source of the run or the path a library
    /// quote's TASTy records.
    pub fn source_path(&self, file: i32) -> Fallible<String> {
        match self.source(file) {
            Ok(f) => Ok(f.name.clone()),
            Err(_) => Ok(self.library_source(file)?.0),
        }
    }

    /// `SourceFile.content` of source file number `file`; empty for a library source that is
    /// missing.
    pub fn source_content(&self, file: i32) -> Fallible<String> {
        match self.source(file) {
            Ok(f) => Ok(f.text.clone()),
            Err(_) => Ok(std::fs::read_to_string(self.library_source(file)?.0).unwrap_or_default()),
        }
    }

    /// Determines the index of the source file of the unit the expansion is in.
    pub fn expansion_file(&self) -> usize {
        let at = self.expansion.in_own_source().without_inlined_call();
        Sources::new(&self.sources).map_or(0, |sources| sources.index(at.start()))
    }

    /// Gets source file number `file` of the run or of the code of `typeChecks`.
    pub fn source(&self, file: i32) -> Fallible<&SourceFile> {
        let source = match file {
            CHECKED_CODE => self.typer.checked_code.as_ref(),
            _ => self.sources.get(file as usize),
        };
        source.ok_or(Refusal::gap("a position in no source file"))
    }

    /// `span` as the number of its source file and its offsets in that file, in UTF-16 units.
    pub fn located(&self, span: Span) -> Answer {
        if !span.exists() || span.is_in_other_source() || self.sources.is_empty() {
            return unsupported("a position outside the sources of the unit");
        }
        let span = span.without_inlined_call();
        let sources = Sources::new(&self.sources).map_err(|_| "sources of more than 1 GiB")?;
        let i = sources.index(span.start());
        let (base, f) = sources.files()[i];
        Ok((at_numbers(i as i32, (f, base), span), None))
    }

    /// Makes the span of `at`; one in the code of `typeChecks` or a library source, whose
    /// offsets it keeps, in another source. An offset past the end of its source lies at the end.
    pub fn span_of(&self, at: At) -> Fallible<Span> {
        if at.file == CHECKED_CODE {
            let f = self.source(at.file)?;
            return Ok(at.span(|units| f.advance_utf16(0, units as usize))?.in_other_source());
        }
        let sources = Sources::new(&self.sources).map_err(|_| "sources of more than 1 GiB")?;
        match sources.files().get(at.file as usize) {
            Some(&(base, f)) => at.span(|units| base + f.advance_utf16(0, units as usize).min(f.len())),
            None => {
                self.library_source(at.file)?;
                Ok(at.span(|units| units)?.in_other_source())
            }
        }
    }
}

/// The numbers of `span` in source `f` at offset `base`: number `file` and the start, the end and
/// the point.
fn at_numbers(file: i32, (f, base): (&SourceFile, Offset), span: Span) -> Vec<i32> {
    let units = |offset: Offset| utf16(f, offset - base);
    vec![file, units(span.start()), units(span.end()), units(span.point())]
}

/// The UTF-16 units of `f` before byte offset `offset`.
fn utf16(f: &SourceFile, offset: Offset) -> i32 {
    f.utf16_units(offset) as i32
}
