// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The alternative of an overloaded selection, or a qualifier view once none applies (dotty's
//! `adaptOverloaded` falling back to `tryInsertImplicitOnQualifier`).

use super::super::refusal::RefusalKind;
use super::super::{Pt, Typer, overloads::Unchosen};
use super::Retried;
use super::trial::CallTrial;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, TName};
use tasty::SymbolId;

/// The alternative of an overloaded selection the arguments of its call choose.
pub enum Chosen {
    Sym(SymbolId),
    Unchosen(Unchosen),
    /// None, but a view on the qualifier applies: the selection typed with it.
    Viewed(TNodeId),
}

impl Typer<'_> {
    /// Chooses the alternative that selection `id` of `name`, `selection`, of several members
    /// denotes, as `choose_reference` does; if none applies to the arguments of `proto`, as
    /// `1.max(big)` with `big: BigInt`, the choice is undone and the selection typed with a view of
    /// its qualifier, if one applies (dotty's `adaptOverloaded` falling back to
    /// `tryInsertImplicitOnQualifier`). A choice refused, or failed before, is not tried again, nor
    /// one with an error in an argument typed for it, as `x.length` of `a.m(x => x.length, "s")`
    /// where all alternatives take an `Int => Int` first (dotty's `pretypeArgs`).
    pub fn chosen_or_viewed(
        &mut self,
        (id, name): (NodeId, TName),
        selection: Retried,
        proto: usize,
    ) -> Chosen {
        let (prefix, ctx, pt) = (selection.prefix, selection.ctx, Pt::Fun(proto));
        let choose = |t: &mut Self, syms: &[SymbolId]| {
            t.choose_reference(id, (syms, Some(prefix)), pt, ctx).map_or_else(Chosen::Unchosen, Chosen::Sym)
        };
        let failed = (id, self.zonk(prefix));
        if selection.name == names::nme::CONSTRUCTOR
            || self.is_extension_apply(pt)
            || self.late_views.failed.contains_key(&failed)
        {
            return choose(self, &selection.syms);
        }

        let trial = CallTrial::start_keeping_args(self, proto);
        self.late_views.pretyping_errs = false;
        let chosen = choose(self, &selection.syms);
        let pretyping_errs = std::mem::take(&mut self.late_views.pretyping_errs);
        let erred = matches!(&chosen, Chosen::Unchosen(e) if e.what.kind == RefusalKind::Error);
        if !erred || trial.refused(self) {
            trial.succeed(self, proto);
            return chosen;
        }
        trial.undo(self, proto);

        if pretyping_errs {
            return choose(self, &selection.syms);
        }
        let syms = selection.syms.clone();
        let viewed = self.spliced(selection.qual);
        let typed = |t: &mut Self| t.typed_select(id, viewed, name, pt, ctx);
        if let Some(tree) = self.with_view(id, selection, proto, typed) {
            self.late_views.viewed.insert(tree);
            return Chosen::Viewed(tree);
        }
        if self.late_views.open > 0 {
            self.late_views.failed.insert(failed, Vec::new());
        }
        choose(self, &syms)
    }
}
