// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The alternative of an overloaded selection, or a qualifier view once none applies (dotty's
//! `adaptOverloaded` falling back to `tryInsertImplicitOnQualifier`).

use super::super::refusal::RefusalKind;
use super::super::{Pt, Refusal, Typer, overloads::Unchosen};
use super::trial::CallTrial;
use crate::ctx::Ctx;
use syntax::ast::NodeId;
use tasty::{SymbolId, TypeId};

/// The alternative of an overloaded selection the arguments of its call choose.
pub enum Chosen {
    Sym(SymbolId),
    Unchosen(Unchosen),
    /// None, but a view on the qualifier applies; the selection is to be typed again with it.
    Viewed,
}

impl Typer<'_> {
    /// Chooses the alternative of `syms`, members of `prefix`, that selection `id` denotes, as
    /// `choose_reference` does; if none applies to the arguments of `pt` and the selection's
    /// qualifier view was deferred, as `1.max(big)` with `big: BigInt`, the choice is undone
    /// and the view tried, to be typed with if it applies (dotty's `adaptOverloaded` falling back
    /// to `tryInsertImplicitOnQualifier`). A choice refused, or failed before, is not tried again.
    pub fn chosen_or_viewed(
        &mut self,
        id: NodeId,
        (syms, prefix): (&[SymbolId], TypeId),
        pt: Pt,
        ctx: Ctx,
    ) -> Chosen {
        let overloaded = self.late_views.deferred.get(&id).is_some_and(|d| d.syms.len() > 1);
        let deferred = if overloaded { self.late_views.deferred.remove(&id) } else { None };
        let (Pt::Fun(proto), Some(d)) = (pt, deferred) else {
            return self
                .choose_reference(id, (syms, Some(prefix)), pt, ctx)
                .map_or_else(Chosen::Unchosen, Chosen::Sym);
        };
        if !self.late_views.failed.contains(&id) {
            let trial = CallTrial::start_keeping_args(self, proto);
            let chosen = self.choose_reference(id, (syms, Some(prefix)), pt, ctx);
            let failed =
                chosen.as_ref().is_err_and(|e| Refusal::from(e.what).kind == RefusalKind::FailedTrial);
            if !failed || trial.refused(self) {
                trial.succeed(self, proto);
                self.late_views.deferred.extend(chosen.is_ok().then_some((id, d)));
                return chosen.map_or_else(Chosen::Unchosen, Chosen::Sym);
            }
            trial.undo(self, proto);
            self.late_views.failed.insert(id);
        }

        if let Some(view) = self.qualifier_view(d.qual, (d.prefix, &d.syms), &d.name, pt, d.ctx) {
            self.late_views.forced.insert(id, (d.qual, view));
            return Chosen::Viewed;
        }
        self.choose_reference(id, (syms, Some(prefix)), pt, ctx).map_or_else(Chosen::Unchosen, Chosen::Sym)
    }
}
