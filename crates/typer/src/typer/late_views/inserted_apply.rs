// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Views on a value whose inserted `apply` does not take the arguments of its call (dotty's
//! `tryWithImplicitOnQualifier` on the `fun.apply` of `tryInsertApplyOrImplicit`).

use super::super::implicits::QualifierView;
use super::super::{Pt, Typer};
use super::Call;
use super::trial::CallTrial;
use crate::tpd::TNodeId;
use names::nme;
use tasty::Type;

impl Typer<'_> {
    /// Types `call` of `f`; if `f` is a value whose `apply` the call selects and the call fails,
    /// as `fn(1)` of `fn: (Int, String) => String`, the call is undone and typed again on `f`
    /// converted by a view to a type whose `apply` takes the arguments, if one applies; a call
    /// refused is kept.
    pub fn call_of_value(&mut self, call: Call, f: TNodeId) -> TNodeId {
        let tpe = self.tpd.tpe(f);
        let info = self.method_info(tpe).unwrap_or(tpe);
        if matches!(self.u.ty(info), Type::Method { .. } | Type::Poly { .. } | Type::Error)
            || self.late_views.failed.contains(&call.fun)
        {
            return self.typed_call(call, f);
        }
        let site = self.widen_if_unstable(tpe);
        let Some(found) = self.members_found(site, nme::APPLY, false) else {
            return self.typed_call(call, f);
        };
        let trial = CallTrial::start_keeping_unadapted(self, call.proto);
        let tree = self.typed_call(call, f);
        if !trial.failed(self, tree) || trial.refused(self) {
            trial.succeed(self, call.proto);
            return tree;
        }
        trial.undo(self, call.proto);
        self.late_views.failed.insert(call.fun);

        let pt = Pt::Fun(call.proto);
        match self.qualifier_view(f, (site, &found.syms), nme::APPLY, pt, call.fun_ctx) {
            Some(QualifierView::Converted(converted)) => self.typed_call(call, converted),
            _ => self.typed_call(call, f),
        }
    }
}
