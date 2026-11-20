// Derived from Scala.js 1.22.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   ir/shared/src/main/scala/org/scalajs/ir/Position.scala

use std::sync::Arc;

/// A source position: the source file's URI and a zero-based line and column.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Position {
    pub source: Arc<str>,
    pub line: i32,
    pub column: i32,
}

impl Position {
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
