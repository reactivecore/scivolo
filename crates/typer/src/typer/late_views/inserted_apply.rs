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
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Types `call` of `f`; if `f` is a value whose `apply` the call selects and the call fails,
    /// as `fn(1)` of `fn: (Int, String) => String`, the call is undone and typed again on `f`
    /// converted by a view to a type whose `apply` takes the arguments, or by the extension method
    /// `apply` of an implicit value, if one applies; a call refused is kept.
    pub fn call_of_value(&mut self, call: Call, f: TNodeId) -> TNodeId {
        let Some(value) = self.applied_value(f) else { return self.typed_call(call, f) };
        if self.late_views.failed.contains(&call.fun) {
            return self.typed_call(call, f);
        }
        let trial = CallTrial::start_keeping_unadapted(self, call.proto);
        let tree = self.typed_call(call, f);
        if !trial.failed(self, tree) || trial.refused(self) {
            trial.succeed(self, call.proto);
            return tree;
        }
        trial.undo(self, call.proto);
        self.late_views.failed.insert(call.fun);
        self.viewed_value(call, f, value)
    }

    /// Finds the type of `f` and its members `apply` if `f` is a value with some.
    pub fn applied_value(&mut self, f: TNodeId) -> Option<(TypeId, Vec<SymbolId>)> {
        let tpe = self.tpd.tpe(f);
        let info = self.method_info(tpe).unwrap_or(tpe);
        if matches!(self.u.ty(info), Type::Method { .. } | Type::Poly { .. } | Type::Error) {
            return None;
        }
        let site = self.widen_if_unstable(tpe);
        let found = self.members_found(site, nme::APPLY, false)?;
        Some((site, found.syms))
    }

    /// Types `call` of value `f`, whose members `apply` of type `site` do not take the arguments, by
    /// a view on `f` if one applies, else with the errors of the call of `f`.
    pub fn viewed_value(&mut self, call: Call, f: TNodeId, (site, syms): (TypeId, Vec<SymbolId>)) -> TNodeId {
        let pt = Pt::Fun(call.proto);
        match self.qualifier_view(f, (site, &syms), nme::APPLY, pt, call.fun_ctx) {
            Some(QualifierView::Converted(converted)) => self.typed_call(call, converted),
            Some(QualifierView::Implicit(c)) => self.call_or_first_errors(call, f, |t| {
                let apply = t.implicit_apply(f, c, pt, call.fun_ctx);
                t.typed_call(call, apply)
            }),
            _ => self.typed_call(call, f),
        }
    }
}
