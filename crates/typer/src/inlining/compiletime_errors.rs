// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/Inliner.scala
//   compiler/src/dotty/tools/dotc/inlines/Inlines.scala
//! The errors of the operations of `scala.compiletime`.

use super::{Inlining, Unsupported};
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::constant::Constant as C;
use syntax::ast::{Span, TName};
use tasty::{Type, TypeId};

/// The error of `requireConst` of a value that is not constant, before the value shown.
const NOT_CONSTANT: &str = "expected a constant value but found: ";

impl Inlining<'_> {
    /// Reports that argument `arg` of `requireConst` is not constant, at the outermost call if the
    /// call was inlined; refused for an argument it does not show.
    pub fn not_constant(&mut self, arg: TNodeId) -> Result<(), Unsupported> {
        let span = self.tpd.span(arg);
        let shown = self.code(arg, false).ok_or((span, "requireConst of a value it does not show"))?;
        self.report_inlined(span, format!("{NOT_CONSTANT}{shown}").into());
        Ok(())
    }

    /// Reports dotty's `NotConstant` (E182) for `constValue` of type `t`, written at `span`, and
    /// returns an error tree; refused for a match type, whose message has a note, and for an
    /// operation on constants we do not evaluate.
    pub fn not_constant_type(&mut self, t: TypeId, span: Span) -> Result<TNodeId, Unsupported> {
        let dealiased = self.u.dealias(t);
        if matches!(self.u.ty(dealiased), Type::Match { .. }) {
            return Err((span, "constValue of a match type that is not constant").into());
        }
        if self.has_unevaluated_op(dealiased) {
            return Err((span, "constValue of an operation on constants it does not evaluate").into());
        }
        let shown = self.u.show_user(t);
        self.note_error_source(span);
        self.report_inlined(span, crate::typer::errors::not_constant(&shown));
        Ok(self.error_tree(span))
    }

    /// Reports the message of `call` of `error` at the outermost call.
    pub fn issue_error(&mut self, call: TNodeId) -> Result<(), Unsupported> {
        let (_, vargss) = self.call_args(call);
        let [args] = vargss.as_slice() else { return Ok(()) };
        let [msg] = args.as_slice() else { return Ok(()) };
        let tpe = self.tpd.tpe(*msg);
        let Some(C::String(text)) = self.constant_of_type(tpe) else {
            return Err(
                (self.tpd.span(*msg), "compiletime.error with a message that is not a literal").into()
            );
        };
        self.error(self.outermost_span, String::from_utf16_lossy(&text));
        Ok(())
    }

    /// Makes an erroneous tree at `span` in place of an operation that reported an error.
    pub fn error_tree(&mut self, span: Span) -> TNodeId {
        let name = TName { name: self.names.intern(nme::ERROR), is_type: false };
        let tpe = self.u.intern_type(Type::Error);
        self.tpd.node(T::Ident { name }, span, Some(tpe), None)
    }

    /// Reports error `msg` about the code at `span`, at the outermost call if that was inlined.
    pub fn report_inlined(&mut self, span: Span, msg: syntax::diag::Message) {
        let at = if self.depth == 0 { span } else { self.outermost_span };
        self.count_speculative_error();
        self.host.inlined_error(at, span, msg);
    }
}
