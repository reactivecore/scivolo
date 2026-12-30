// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/inlines/Inlines.scala
//! The searches of implicit arguments from an expansion, whose inline candidates, after the typer,
//! expand in the search, as in dotty's inlining phase: one whose expansion reports an error fails.

use super::{Inlining, Unsupported};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::{Refusal, RefusalKind};
use names::nme;
use syntax::ast::Span;
use tasty::{SymbolId, TypeId};

impl Inlining<'_> {
    /// Searches an implicit argument of type `pt` without the candidates `ignored` at `at` in `ctx`,
    /// its type variables instantiated if `force`; after the typer, its inline calls are expanded.
    /// Refused at the outermost call if a candidate's macro suspends the file.
    pub fn searched(
        &mut self,
        (pt, ignored): (TypeId, &[SymbolId]),
        at: Span,
        (ctx, force): (Ctx, bool),
    ) -> Result<Option<TNodeId>, Unsupported> {
        let around = ctx.after_typer.then(|| self.take_around());
        let outer = self.host.swap_around_search(around);
        let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
        let found = self.host.summon(lent, (pt, ignored), at, (ctx, force));

        if let Some(mut around) = self.host.swap_around_search(outer) {
            self.swap_around(&mut around);
        }
        let suspended = |r: Refusal| r.kind == RefusalKind::Suspended;
        found.map_err(|r| (if suspended(r) { self.outermost_span } else { at }, r).into())
    }

    /// Expands candidate `found`, a call with a context recorded, of the implicit search that runs
    /// after the typer, owned by `owner` (dotty's `typedImplicit` in the inlining phase, where
    /// `adapt` inlines the candidate): in the expansion around the search, or in the code of a
    /// `typeChecks`, whose warnings are dropped. `None` if the expansion reports an error, which
    /// is taken back, or is refused for one dotty reports.
    pub fn expanded_candidate(
        &mut self,
        found: TNodeId,
        owner: SymbolId,
    ) -> Result<Option<TNodeId>, Unsupported> {
        let mark = self.host.error_count();
        let Some(mut around) = self.host.swap_around_search(None) else {
            self.checked = true;
            self.enclosing_call = self.host.checked_call().within;
            let expanded = self.expanded_or_failed(found, owner);
            self.host.errors_since(mark);
            return expanded;
        };

        self.swap_around(&mut around);
        let expanded = self.expanded_or_failed(found, owner);
        self.swap_around(&mut around);
        self.host.swap_around_search(Some(around));
        expanded
    }

    /// Expands `found` as `expanded_candidate` does, the warnings of an expansion that succeeds kept;
    /// a construct outside the subset beside a reported error fails it too.
    fn expanded_or_failed(
        &mut self,
        found: TNodeId,
        owner: SymbolId,
    ) -> Result<Option<TNodeId>, Unsupported> {
        let (mark, refusals) = (self.host.error_count(), self.host.refusal_mark());
        let outer = self.speculative_errors.replace(0);
        let expanded = self.transform(found, owner);
        let errors = std::mem::replace(&mut self.speculative_errors, outer).unwrap_or(0);
        let rejected = expanded.as_ref().is_err_and(|e| e.refusal.kind == RefusalKind::DottyError);
        if errors == 0 && !rejected {
            return expanded.map(Some);
        }

        self.host.errors_since(mark);
        if let Err(refused) = expanded
            && !(rejected || errors > 0 && refused.refusal.kind == RefusalKind::Gap)
        {
            return Err(refused);
        }
        let now = self.host.refusal_mark();
        if let Some(m) = refusals.filter(|m| now.is_some_and(|n| n.errs_only_since(m))) {
            self.host.restore_refusals(m);
        }
        Ok(None)
    }

    /// Gives the definitions in implicit argument `found` the owner `owner` and expands its inline
    /// calls, if the search has not.
    pub fn placed_argument(&mut self, found: TNodeId, owner: SymbolId) -> Result<TNodeId, Unsupported> {
        self.reown(found, owner);
        let after_typer = self.after_typer || self.ctx.is_some_and(|c| c.after_typer);
        if after_typer && self.inline_ref_in(found, 0).is_none() {
            return Ok(found);
        }
        self.outside_expansion(|i| i.transform(found, owner))
    }

    /// How many nodes the body of the inline method `found` calls has if the body is only a
    /// `compiletime.error` of a literal, as in `inline given g: T = error("g fails")`.
    pub fn error_body_size(&mut self, found: TNodeId) -> Option<usize> {
        let def = self.inline_method(found).ok()??;
        let T::DefDef { rhs: Some(rhs), .. } = *self.tpd.tree(def) else { return None };
        let call = match *self.tpd.tree(rhs) {
            T::Typed { expr, .. } => expr,
            _ => rhs,
        };
        let T::Apply { args, .. } = *self.tpd.tree(call) else { return None };
        let &[msg] = self.tpd.items(args) else { return None };
        let literal = matches!(self.tpd.tree(msg), T::Literal { .. });
        let error = self.compiletime_op(call).as_deref() == Some(nme::ERROR_METHOD);
        (literal && error).then(|| self.tpd.subtrees(rhs).len())
    }

    /// Whether the code being expanded is that of a candidate of an implicit search.
    pub fn speculating(&self) -> bool {
        self.speculative_errors.is_some()
    }

    /// Counts an error reported in the expansion of a candidate.
    pub fn count_speculative_error(&mut self) {
        if let Some(n) = &mut self.speculative_errors {
            *n += 1;
        }
    }
}
