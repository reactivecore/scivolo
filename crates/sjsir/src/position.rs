// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Position.scala

use std::sync::Arc;

/// First byte of an absent position.
pub const POS_NONE: u8 = 0xff;
/// Format bits of the first byte of a full position: file, line and column.
pub const POS_FULL: u8 = 0x07;
/// Format bits of the first byte of a position whose line diff takes 16 bits.
pub const POS_SHORT_LINE: u8 = 0x03;
/// Mask of the format bits of a full or 16-bit line diff position.
pub const POS_FORMAT_MASK: u8 = 0x0f;
/// Shift of the column diff in a one-byte position, whose bit 0 is clear.
pub const COLUMN_DIFF_SHIFT: u32 = 1;
/// Shift of the line diff in a position followed by a byte column, whose bits 0..2 are `01`.
pub const LINE_DIFF_SHIFT: u32 = 2;
/// Bound of a column diff that fits a one-byte position: `-64..64`.
pub const COLUMN_DIFF_BOUND: i32 = 64;
/// Bound of a line diff that fits beside a byte column: `-32..32`.
pub const LINE_DIFF_BOUND: i32 = 32;
/// The columns that fit a byte: `0..256`.
pub const BYTE_COLUMNS: i32 = 256;

/// A source position: the source file's URI and a zero-based line and column.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Position {
    pub source: Arc<str>,
    pub line: i32,
    pub column: i32,
}

impl Position {
    /// Creates the position of zero-based `line` and `column` in `source`.
    pub fn new(source: Arc<str>, line: i32, column: i32) -> Self {
        Position { source, line, column }
    }

    /// Returns the absent position: empty source, line 0, column 0.
    pub fn none() -> Self {
        Position { source: "".into(), line: 0, column: 0 }
    }

    /// Tells whether this equals [`Position::none`].
    pub fn is_none(&self) -> bool {
        self.source.is_empty() && self.line == 0 && self.column == 0
    }
}

impl Default for Position {
    fn default() -> Self {
        Position::none()
    }
}
