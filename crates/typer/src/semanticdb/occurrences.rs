// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/generated/SymbolOccurrence.scala
//   compiler/src/dotty/tools/dotc/semanticdb/generated/Range.scala
//   compiler/src/dotty/tools/dotc/semanticdb/Scala3.scala

use super::infos::SymbolInformation;
use super::proto::Message;
use syntax::ast::Span;
use syntax::source::{Offset, SourceFile};

/// The `Role` of an occurrence that uses its symbol.
pub const REFERENCE: i32 = 1;

/// The `Role` of an occurrence that defines its symbol.
pub const DEFINITION: i32 = 2;

/// The field numbers of `Range` and `SymbolOccurrence`.
mod field {
    pub const START_LINE: u32 = 1;
    pub const START_CHARACTER: u32 = 2;
    pub const END_LINE: u32 = 3;
    pub const END_CHARACTER: u32 = 4;
    pub const RANGE: u32 = 1;
    pub const SYMBOL: u32 = 2;
    pub const ROLE: u32 = 3;
}

/// The occurrences of symbols in one source file and the informations on the symbols it defines,
/// each in the order they were found.
#[derive(Default)]
pub struct Occurrences {
    /// The source file's name, its path as given to the compiler.
    pub file: String,
    pub items: Vec<SymbolOccurrence>,
    pub symbols: Vec<SymbolInformation>,
    /// The encoded `Synthetic` messages.
    pub synthetics: Vec<Message>,
}

/// Where a symbol occurs: 0-based lines and columns in UTF-16 units, the end exclusive.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Range {
    pub start_line: u32,
    pub start_character: u32,
    pub end_line: u32,
    pub end_character: u32,
}

impl Range {
    /// Determines the range of `span`, whose offsets count from `base`, in `source` (dotty's
    /// `range`).
    pub fn of(span: Span, source: &SourceFile, base: Offset) -> Range {
        let at = |offset: Offset| {
            let offset = offset - base;
            (source.offset_to_line(offset) as u32, source.column(offset) as u32)
        };
        let ((start_line, start_character), (end_line, end_character)) = (at(span.start()), at(span.end()));
        Range { start_line, start_character, end_line, end_character }
    }

    /// Encodes the range as a `Range` message.
    pub fn message(&self) -> Message {
        let mut out = Message::default();
        out.enumeration(field::START_LINE, self.start_line as i32);
        out.enumeration(field::START_CHARACTER, self.start_character as i32);
        out.enumeration(field::END_LINE, self.end_line as i32);
        out.enumeration(field::END_CHARACTER, self.end_character as i32);
        out
    }
}

/// An occurrence of a symbol, named as SemanticDB names it, in a role.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct SymbolOccurrence {
    pub range: Range,
    pub symbol: String,
    pub role: i32,
}

impl SymbolOccurrence {
    /// Encodes the occurrence as a `SymbolOccurrence` message.
    pub fn message(&self) -> Message {
        let mut out = Message::default();
        out.message(field::RANGE, &self.range.message());
        out.string(field::SYMBOL, &self.symbol);
        out.enumeration(field::ROLE, self.role);
        out
    }
}
