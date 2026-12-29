// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Extension calls tried again with a more defined qualifier.

use super::late_views::trial::CallTrial;
use super::{Pt, Typer, state::TyperMark};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, TName};

impl Typer<'_> {
    /// Types selection `id` of `name` from `qual` as `extension_or_view_select` does; if that has
    /// an error, as the ambiguous given of `extension [A](f: Cn[A]) def m(using n: N[A])` for `qual`
    /// of type `Cn[?x.St]` with `?x: W[?T]`, undoes it and instantiates the type variables of `qual`
    /// (dotty's `tryExt` and `tryDefineFurther` in `typedSelectWithAdapt`). `None` if there were
    /// any: the selection is to be typed again. An error stays where `qual` has none, a refusal
    /// always.
    pub fn extension_select_or_define(
        &mut self,
        id: NodeId,
        qual: TNodeId,
        name: TName,
        pt: Pt,
        ctx: Ctx,
    ) -> Option<TNodeId> {
        let tpe = self.tpd.tpe(qual);
        let tpe = self.widen_if_unstable(tpe);
        let tpe = self.zonk(tpe);
        if !self.u.has_var(tpe) {
            return Some(self.extension_or_view_select(id, qual, name, pt, ctx));
        }

        let args = match pt {
            Pt::Fun(proto) => Some((CallTrial::start(self, proto), proto)),
            _ => None,
        };
        let trial = TyperMark::trial(self);
        let call = self.extension_or_view_select(id, qual, name, pt, ctx);
        if trial.reports.refused(self) || !trial.reports.failed(self) {
            trial.commit();
            return Some(call);
        }

        match args {
            Some((args, proto)) => args.undo(self, proto),
            None => trial.abandon(self),
        }
        match self.defined_fail_bottom(tpe) {
            Some(_) => None,
            None => Some(self.extension_or_view_select(id, qual, name, pt, ctx)),
        }
    }
}
