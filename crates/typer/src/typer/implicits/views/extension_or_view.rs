// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! A selection that calls the extension methods in scope, else a given extension method or a
//! conversion of its qualifier (dotty's `tryExtensionOrConversion`).

use super::super::super::late_views::trial::CallTrial;
use super::super::super::overloads::NO_APPLICABLE;
use super::super::super::report::MISMATCH;
use super::super::super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, TName};

impl Typer<'_> {
    /// Types selection `id` of `name` from `qual` as a call of the extension methods named `name`
    /// that `ctx` sees; where none of several applies to the arguments of `pt`, none takes
    /// `qual`, or the call does not conform to expected type `pt` (`val f: Int => String =
    /// c.name`), through a given extension method or an implicit conversion of `qual` instead
    /// (dotty's `tryExtensionOrConversion`), as `"a" should "b"` for the overloaded
    /// `extension [T](t: T) def should(m: Matcher[T])` and a conversion of `String` to a class
    /// with `should(right: String)`. A single extension method that takes `qual` is called, also
    /// where its other arguments do not fit, as dotty commits to `name(qual)`. The arguments the
    /// failed extension call typed are kept with their variables' instances, or typed again where
    /// that cannot be (`CallTrial::undo`, dotty's `FunProto.typedArgs`). Without such a
    /// view, the constraint, the implicit dictionary and the diagnostics of the view search are
    /// undone and the extension call typed again, with its failure.
    pub fn extension_or_view_select(
        &mut self,
        id: NodeId,
        qual: TNodeId,
        name: TName,
        pt: Pt,
        ctx: Ctx,
    ) -> TNodeId {
        let trial = match pt {
            Pt::Fun(proto) => Some((CallTrial::start_keeping_args(self, proto), proto)),
            _ => None,
        };
        let before = self.refusal_mark();
        let (attempt, dictionary, diags) =
            (self.constraint.attempt(), self.history.snapshot(), self.diags.items.len());
        let call = self.extension_select(id, qual, name, pt, ctx);
        let overloaded = self.unsupported.as_ref().is_some_and(|r| r.is(NO_APPLICABLE));
        let mismatched = self.unsupported.as_ref().is_some_and(|r| r.is(MISMATCH));
        let applied = trial.is_some();
        if self.unsupported == before.recorded
            || !(overloaded || mismatched)
            || !(applied || matches!(pt, Pt::Type(_)))
        {
            if let Some((trial, proto)) = trial {
                trial.succeed(self, proto);
            }
            return call;
        }

        match trial {
            Some((trial, proto)) => trial.undo(self, proto),
            None => {
                self.restore_refusals(before.clone());
                self.constraint.abandon(attempt);
                self.history.restore(dictionary.clone());
                self.diags.items.truncate(diags);
            }
        }
        let text = self.text(name.name).to_owned();
        if applied && !overloaded && !self.extensions_reject(qual, &text, pt, ctx) {
            return self.extension_select(id, qual, name, pt, ctx);
        }
        let (attempt, viewing) = (self.constraint.attempt(), self.history.snapshot());
        match self.view_select(id, qual, name, pt, ctx) {
            Ok(Some(viewed)) if self.unsupported == before.recorded => viewed,
            _ => {
                self.restore_refusals(before);
                self.constraint.abandon(attempt);
                self.history.restore(viewing);
                self.diags.items.truncate(diags);
                self.extension_select(id, qual, name, pt, ctx)
            }
        }
    }
}
