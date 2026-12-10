// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Span, Tree};
use syntax::diag::{Diagnostic, Level};

impl Typer<'_> {
    /// Marks the messages of the code of `typeChecks` as not listed when dotty reports an error
    /// of an argument of a failed call twice: `qual.m(arg)`, `C(arg)` with an inserted `apply`
    /// or `qual.m[?](arg)` with inferred type arguments, of a method `m` that is not overloaded
    /// (`pretyped` is false), where `arg` itself, not a tree inside it, has the error, as
    /// `q() + x.foo` with `x: Int`. Dotty types such an argument again when it tries a
    /// conversion of `qual` (`tryWithImplicitOnQualifier`, `SelectionProto.isMatchedBy`,
    /// `FunProto.typedArgs`) and keeps the second report.
    pub fn note_retyped_arg_errors(&mut self, fun: NodeId, f: TNodeId, args: &[TNodeId], pretyped: bool) {
        if pretyped || self.checked_code.is_none() {
            return;
        }
        let T::Select { name, .. } = *self.tpd.tree(self.tpd.meth_part(f)) else { return };
        let selected = self.names.text(name.name).to_owned();
        let on_qualifier = match self.ast.tree(fun) {
            Tree::Select { .. } => selected != nme::CONSTRUCTOR,
            Tree::Ident { .. } => selected == nme::APPLY,
            _ => false,
        };
        if on_qualifier && args.iter().any(|&a| self.has_outer_error(a)) {
            self.unlisted_messages();
        }
    }

    /// Whether argument `arg` has the error type and an error was reported at its span, not only
    /// inside it (dotty's `FunProto.hasInnerErrors` false).
    fn has_outer_error(&mut self, arg: TNodeId) -> bool {
        if !self.is_error(arg) {
            return false;
        }
        let span = self.tpd.span(arg);
        let at_arg = |d: &Diagnostic| {
            let at = Span::new(d.start, d.end, d.start);
            d.level == Level::Error && at.start() == span.start() && at.end() == span.end()
        };
        self.diags.items.iter().any(at_arg)
    }
}
