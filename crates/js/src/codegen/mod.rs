//! Scala.js IR from the lowered trees: a port of dotty's `JSCodeGen`.

use crate::Output;
use lower::{Lower, Result, Unsupported};
use syntax::ast::Span;
use typer::tpd::TNodeId;

/// The Scala.js IR files of lowered unit `root`.
pub fn unit(_l: &mut Lower, _root: TNodeId) -> Result<Vec<Output>> {
    Err(Unsupported { at: Span::NONE, what: "Scala.js IR generation".into() })
}
