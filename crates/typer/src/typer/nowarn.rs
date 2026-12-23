// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! `@nowarn` annotations, recorded for the reporting of warnings (dotty's `registerNowarn`).

use crate::typer::Typer;
use syntax::ast::{NodeId, Tree};
use syntax::diag::Nowarn;

/// The class of `@nowarn`.
pub const NOWARN_ANNOT: &str = "scala.annotation.nowarn";

/// Dotty's warning on a `@nowarn` argument that is no constant string.
const NOT_CONSTANT: &str = "filter needs to be a compile-time constant string";

impl Typer<'_> {
    /// Records `@nowarn` annotation `annot` on the definition or expression `annotated`: its
    /// filter is the string literal argument, `""` without one; another argument matches no
    /// warning and is warned about, but a reference or operation, which may be a constant
    /// (dotty's `Typer.registerNowarn` and `Suppression`). An annotated tree without extent, and
    /// an annotation recorded before, are left out.
    pub fn register_nowarn(&mut self, annot: NodeId, annotated: NodeId) {
        let (at, range) = (self.ast.span(annot), self.ast.span(annotated));
        let args = match *self.ast.tree(annot) {
            Tree::Apply { args, .. } => self.ast.items(args).to_vec(),
            _ => Vec::new(),
        };
        let (filter, filter_at) = match args[..] {
            [] => (Some(String::new()), at),
            [arg, ..] => (self.string_value(arg), self.ast.span(arg)),
        };
        if filter.is_none() && !args.first().is_some_and(|&a| self.may_be_constant(a)) {
            self.warning_at(filter_at, NOT_CONSTANT);
        }
        let nowarn = Nowarn {
            annotation: (at.start(), at.end()),
            range: (range.start(), range.end()),
            filter,
            filter_at: filter_at.point(),
        };
        if range.start() < range.end() {
            self.diags.add_nowarn(nowarn);
        }
    }

    /// Whether argument `arg` is a reference or an operation, which may be a constant string.
    fn may_be_constant(&self, arg: NodeId) -> bool {
        match *self.ast.tree(arg) {
            Tree::NamedArg { arg, .. } | Tree::Parens { t: arg } => self.may_be_constant(arg),
            Tree::Ident { .. } | Tree::Select { .. } | Tree::InfixOp { .. } => true,
            _ => false,
        }
    }
}
