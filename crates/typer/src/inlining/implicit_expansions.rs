// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/inlines/Inlines.scala
//! The implicit arguments found after the typer, checked as dotty's search in its inlining phase
//! checks them: a candidate whose inline expansion reports an error fails, and the search goes on.

use super::{Inlining, Unsupported};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::{ExpansionFailure, RefusalKind, candidate_method};
use names::nme;
use syntax::ast::Span;
use tasty::{SymbolId, TypeId};

/// The candidates one search after the typer may find failing their inline expansion before it
/// is refused.
const MAX_FAILED_EXPANSIONS: usize = 16;

/// The refusal of a search after the typer whose found candidates failed their inline expansion
/// `MAX_FAILED_EXPANSIONS` times.
const REPEATED_FAILURES: &str = "an implicit search whose candidates fail their inline expansion";

impl Inlining<'_> {
    /// The implicit argument of type `pt` without the candidates `ignored` at `at` in `ctx`, its
    /// type variables instantiated if `force`; after the typer, one whose inline expansion reports
    /// an error failing as a candidate and the search made again (dotty's `typedImplicit` in the
    /// inlining phase, where `adapt` inlines the candidate); the candidates that failed so are
    /// kept for the message of a search that finds none (`FailedInlines::expanded`). Refused once
    /// `MAX_FAILED_EXPANSIONS` candidates failed so.
    pub fn found_expanding(
        &mut self,
        (pt, ignored): (TypeId, &[SymbolId]),
        at: Span,
        (ctx, force): (Ctx, bool),
    ) -> Result<Option<TNodeId>, Unsupported> {
        let before = self.host.failed_inlines().map(|f| f.len());
        let checks = self.after_typer && before.is_some();
        let mut result = Ok(None);
        let mut expanded = Vec::new();
        for tries in 0..=MAX_FAILED_EXPANSIONS {
            let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
            result = self
                .host
                .summon(lent, (pt, ignored), at, (ctx, force))
                .map_err(|r| Unsupported::from((at, r)));
            let Ok(&Some(found)) = result.as_ref() else { break };
            if !checks {
                break;
            }
            match self.fails(found, ctx.owner) {
                Ok(false) => break,
                Ok(true) if tries < MAX_FAILED_EXPANSIONS => {
                    let body = self.error_body_size(found);
                    expanded.extend(ExpansionFailure::of(self.u, self.tpd, found, body))
                }
                Ok(true) => result = Err((at, REPEATED_FAILURES).into()),
                Err(refused) => {
                    result = Err(refused);
                    break;
                }
            }
        }
        if let (Some(len), Some(failed)) = (before, self.host.failed_inlines()) {
            failed.truncate(len);
            failed.set_expanded(expanded);
        }
        result
    }

    /// Expands a copy of candidate `found`, a call with a context recorded, of an implicit search in
    /// the code of a `typeChecks` that expands after the typer, owned by `owner` (dotty's
    /// `typedImplicit` in the inlining phase); `None` if the expansion reports an error.
    pub fn expanded_candidate(
        &mut self,
        found: TNodeId,
        owner: SymbolId,
    ) -> Result<Option<TNodeId>, Unsupported> {
        self.checked = true;
        self.enclosing_call = self.host.checked_call().within;
        self.expanded_copy(found, owner)
    }

    /// How many nodes the body of the inline method `found` calls has if the body is only a
    /// `compiletime.error` of a literal, as in `inline given g: T = error("g fails")`.
    fn error_body_size(&mut self, found: TNodeId) -> Option<usize> {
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

    /// Whether `expanded_copy` of implicit argument `found` fails, one that passed not expanded again.
    fn fails(&mut self, found: TNodeId, owner: SymbolId) -> Result<bool, Unsupported> {
        let key = candidate_method(self.tpd, found).map(|m| (m, self.tpd.tpe(found)));
        let passed =
            |i: &mut Self| key.is_some_and(|(m, t)| i.host.failed_inlines().is_some_and(|f| f.passed(m, t)));
        if self.inline_ref_in(found, 0).is_none() || passed(self) {
            return Ok(false);
        }
        let fails = self.expanded_copy(found, owner)?.is_none();
        if let (false, Some((m, t)), Some(f)) = (fails, key, self.host.failed_inlines()) {
            f.pass(m, t);
        }
        Ok(fails)
    }

    /// Expands a copy of implicit argument `found`, owned by `owner`; `None` if that records a
    /// failed inline call, `found` itself recorded if its expansion reports an error and no
    /// implicit's call inside it failed; its errors taken back, a refusal of an error dotty
    /// reports there too failing it.
    fn expanded_copy(&mut self, found: TNodeId, owner: SymbolId) -> Result<Option<TNodeId>, Unsupported> {
        let key = candidate_method(self.tpd, found).map(|m| (m, self.tpd.tpe(found)));
        let failed = self.host.failed_inlines().map_or(0, |f| f.len());
        let copy = self.fresh_copy(found)?;
        let (mark, refusals) = (self.host.error_count(), self.host.refusal_mark());
        let outer = self.speculative_errors.replace(0);
        let expanded = self.outside_expansion(|i| i.transform(copy, owner));
        let errors = std::mem::replace(&mut self.speculative_errors, outer).unwrap_or(0);
        self.host.errors_since(mark);
        let rejected = expanded.as_ref().is_err_and(|e| e.refusal.kind == RefusalKind::DottyError);
        if let (Some((m, t)), Some(f)) = (key, self.host.failed_inlines())
            && f.len() == failed
            && (errors > 0 || rejected)
        {
            f.add(m, t);
        }
        let fails = self.host.failed_inlines().is_some_and(|f| f.len() > failed);
        if !fails {
            return expanded.map(Some);
        }
        if let Err(refused) = expanded
            && refused.refusal.kind != RefusalKind::DottyError
        {
            return Err(refused);
        }
        let now = self.host.refusal_mark();
        if let Some(m) = refusals.filter(|m| now.is_some_and(|n| n.errs_only_since(m))) {
            self.host.restore_refusals(m);
        }
        Ok(None)
    }

    /// Call `call` of the inline method `def` expanded by `expand`; in the expansion of a
    /// copy of an implicit argument, the call recorded as failing if `def` is an implicit, its
    /// expansion reported an error or was refused for one dotty reports, and no implicit's call
    /// inside it failed (a `compiletime.error` in a candidate fails the candidate).
    pub fn recorded_expansion(
        &mut self,
        call: TNodeId,
        def: TNodeId,
        expand: impl FnOnce(&mut Self) -> Result<TNodeId, Unsupported>,
    ) -> Result<TNodeId, Unsupported> {
        let Some(errors) = self.speculative_errors else { return expand(self) };
        let failed = self.host.failed_inlines().map_or(0, |f| f.len());
        let expanded = expand(self);
        let rejected = expanded.as_ref().is_err_and(|e| e.refusal.kind == RefusalKind::DottyError);
        let reported = rejected || self.speculative_errors.is_some_and(|n| n > errors);
        let inner = self.host.failed_inlines().is_some_and(|f| f.len() > failed);
        let implicit = self.tpd.sym(def).filter(|&m| self.u.symbol(m).is_implicit());
        if let (true, false, Some(method)) = (reported, inner, implicit) {
            let tpe = self.tpd.tpe(call);
            if let Some(f) = self.host.failed_inlines() {
                f.add(method, tpe);
            }
        }
        expanded
    }

    /// Whether the code being expanded is a copy of an implicit argument, expanded to check it.
    pub fn speculating(&self) -> bool {
        self.speculative_errors.is_some()
    }

    /// Counts an error reported in the expansion of a copy of an implicit argument.
    pub fn count_speculative_error(&mut self) {
        if let Some(n) = &mut self.speculative_errors {
            *n += 1;
        }
    }
}
