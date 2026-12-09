// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! The selection of `C.unapply` or `C.unapplySeq` (dotty's `trySelectUnapply`).

use super::super::extension_calls::extension_ctx;
use super::super::implicits::Goal;
use super::super::not_a_member::MEMBER_NOT_FOUND;
use super::super::refusal::Refusal;
use super::super::{Pt, Typer};
use super::eta_extract::eta_may_extract;
use super::{UnapplyPattern, proto};
use crate::ctx::{Ctx, Mode};
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::{NodeId, Span, TName, Tree};
use syntax::diag::Level;

/// The refusal of an extractor whose selected method is not `unapply` or `unapplySeq`.
pub const NOT_AN_EXTRACTOR: Refusal = Refusal::gap("not an extractor");

/// The failure of an extractor whose path is an error already reported.
pub const ERRONEOUS_EXTRACTOR: Refusal = Refusal::gap("erroneous extractor");

/// The refusal of an extractor without a member, extension or view `unapply` or `unapplySeq`.
const NO_EXTRACTOR_METHOD: Refusal = Refusal::gap("extractor without unapply");

/// The refusal of a selection of a member the qualifier does not have.
const MISSING_MEMBER: Refusal = Refusal::gap(MEMBER_NOT_FOUND);

impl UnapplyPattern {
    /// Selects the extractor method of `qual` as `select_unapply` does or, if that fails with
    /// errors or a missing member, as `untpd.GenericApply` for an alias `GenericApply` without a
    /// term, or `qual` has no `unapply` or `unapplySeq` and `qual` names a type alias of a
    /// class, that of the class's companion object, as `Block` for
    /// `type Block = Trees.Block[Int]`; the errors of the first try if both fail, the second if it
    /// is refused (`Typer::refused_since`). Each failed try
    /// followed by another has its changes to the constraint and the implicit dictionary undone.
    pub fn unapply_fun(&self, t: &mut Typer<'_>, qual: NodeId) -> Result<(TNodeId, bool), Refusal> {
        let (reported, unsupported) = (t.diags.items.len(), t.refusal_mark());
        let (before, dictionary) = (t.constraint.attempt(), t.history.snapshot());
        let first = self.select_unapply(t, qual, true);
        let first_refusal = t.refusal_mark();
        let missing = unsupported.recorded.is_none()
            && first_refusal.recorded.as_ref().is_some_and(|r| r.is(MISSING_MEMBER));
        let failed = missing
            || match first {
                Ok(_) => has_errors_since(t, reported),
                Err(what) => what == NOT_AN_EXTRACTOR || what == NO_EXTRACTOR_METHOD,
            };
        if !failed || t.unsupported != unsupported.recorded && !missing {
            return first;
        }
        t.restore_refusals(unsupported.clone());

        let first_diags = t.diags.items[reported..].to_vec();
        t.retract_diags(reported);
        let kept = t.diags.items.len();
        let alias = self.followed_type_alias(t, qual);
        if let Ok(Some(companion)) = alias {
            t.constraint.abandon(before);
            t.history.restore(dictionary.clone());
            let second = self.select_unapply(t, companion, false);
            let clean = t.unsupported == unsupported.recorded;
            if second.is_ok() && !has_errors_since(t, kept) && clean || t.refused_since(&unsupported) {
                return second;
            }
            t.retract_diags(kept);
            t.restore_refusals(unsupported);
            t.constraint.abandon(before);
            t.history.restore(dictionary);
        }
        if first == Err(NO_EXTRACTOR_METHOD) {
            return self.select_unapply(t, qual, false);
        }
        t.restore_refusals(first_refusal);
        alias?;

        let completed = t.diags.items.split_off(kept);
        t.diags.items.truncate(reported);
        t.diags.items.extend(first_diags.into_iter().chain(completed));
        first
    }

    /// Selects `qual.unapply` for extractor `qual`, typed as an expression, a member or an
    /// extension method, or `qual.unapplySeq` if it has neither, an overloaded one applied to a
    /// value of the scrutinee's type; whether it is `unapplySeq` (dotty's `trySelectUnapply`).
    /// With `stop_without`, stops before the selection if `qual` names overloaded methods, or has
    /// neither, is no `Dynamic` and no implicit view may give it one. An extension `unapply`
    /// beside an `unapplySeq` is chosen if it applies to `qual`. Refuses an `unapply` an implicit
    /// view may give beside an `unapplySeq`.
    fn select_unapply(
        &self,
        t: &mut Typer<'_>,
        qual: NodeId,
        stop_without: bool,
    ) -> Result<(TNodeId, bool), Refusal> {
        let unsupported = t.unsupported.clone();
        let ctx = self.ctx.with_mode(Mode::NONE);
        if stop_without && names_no_extractor(t, qual, ctx) {
            return Err(NO_EXTRACTOR_METHOD);
        }
        let ident = matches!(t.ast.tree(qual), Tree::Ident { .. });
        let typed = t.typed(qual, Pt::Any, if ident { ctx.with_mode(Mode::EXTRACTOR) } else { ctx });
        if t.splices.contains_key(&qual) {
            t.tpd.get_mut(typed).span = t.ast.span(qual).start_pos();
        }
        if t.is_error(typed) {
            return Err(ERRONEOUS_EXTRACTOR);
        }
        let tpe = t.tpd.tpe(typed);
        let tpe = t.widen_if_unstable(tpe);
        let member = t.members_found(tpe, nme::UNAPPLY, false).is_some();
        let extension = !member && t.extension_visible(nme::UNAPPLY, ctx);
        let seq_found = !member
            && (t.members_found(tpe, nme::UNAPPLY_SEQ, false).is_some()
                || t.extension_visible(nme::UNAPPLY_SEQ, ctx));
        let seq = seq_found && !(extension && self.extension_applies(t, qual, typed, ctx)?);
        if seq && view_may_supply(t, typed, nme::UNAPPLY, ctx) {
            return Err(Refusal::gap("unapply of an implicit view beside unapplySeq"));
        }
        if stop_without
            && !(member || extension || seq_found)
            && t.unsupported == unsupported
            && !t.derives_dynamic(typed)
            && !view_may_supply(t, typed, nme::UNAPPLY, ctx)
            && !view_may_supply(t, typed, nme::UNAPPLY_SEQ, ctx)
        {
            return Err(NO_EXTRACTOR_METHOD);
        }
        self.select_named(t, qual, typed, seq, ctx)
    }

    /// Whether `qual.unapply`, `qual` typed as `typed`, selects an extension `unapply` that
    /// applies to `qual`, tried without effects before `unapplySeq` (dotty's first try of
    /// `trySelectUnapply`): it fails on an error or a failed trial; refuses a try refused
    /// otherwise, and a failed one among several visible extension methods `unapply`, which
    /// dotty resolves against the scrutinee's type.
    fn extension_applies(
        &self,
        t: &mut Typer<'_>,
        qual: NodeId,
        typed: TNodeId,
        ctx: Ctx,
    ) -> Result<bool, Refusal> {
        let (reported, mark) = (t.diags.items.len(), t.refusal_mark());
        let ((tried, refused), clean, _) = t.speculatively(|t| {
            let tried = self.select_named(t, qual, typed, false, ctx);
            (tried, t.refused_since(&mark))
        });
        let errors = has_errors_since(t, reported);
        t.retract_diags(reported);
        let applies = tried.is_ok() && clean && !errors;
        if refused || !applies && extension_alternatives(t, ctx) > 1 {
            return Err(Refusal::gap("extension unapply beside unapplySeq"));
        }
        Ok(applies)
    }

    /// Selects `qual.unapplySeq` if `seq`, else `qual.unapply`, `qual` typed as `typed`, applied
    /// to a value of the scrutinee's type; refuses a method of another name or outside the subset.
    fn select_named(
        &self,
        t: &mut Typer<'_>,
        qual: NodeId,
        typed: TNodeId,
        seq: bool,
        ctx: Ctx,
    ) -> Result<(TNodeId, bool), Refusal> {
        let unsupported = t.unsupported.clone();
        let tpe = t.tpd.tpe(typed);
        let tpe = t.widen_if_unstable(tpe);
        let span = t.ast.span(qual);
        let splice = t.ast.node(Tree::TypeTree);
        t.ast.with_span(splice, t.tpd.span(typed));
        t.splices.insert(splice, typed);
        let name = TName { name: t.name(if seq { nme::UNAPPLY_SEQ } else { nme::UNAPPLY }), is_type: false };
        let select = t.ast.node(Tree::Select { qualifier: splice, name });
        t.ast.with_span(select, Span::synthetic(span.start(), span.end()));
        let text = t.text(name.name).to_owned();
        let pt = proto::scrutinee_proto(t, tpe, &text, self.scrutinee, ctx);
        let unapp = t.typed_select(select, splice, name, pt, ctx);
        if t.unsupported != unsupported {
            return Err(Refusal::gap("extractor outside the subset"));
        }

        let chosen = t.tpd.sym(t.tpd.meth_part(unapp)).map(|s| t.u.symbol(s).name.as_str());
        if chosen != Some(t.text(name.name)) {
            return Err(NOT_AN_EXTRACTOR);
        }
        Ok((unapp, seq))
    }
}

/// Whether errors were reported from `mark` on.
pub fn has_errors_since(t: &Typer<'_>, mark: usize) -> bool {
    t.diags.items[mark..].iter().any(|d| d.level == Level::Error)
}

/// Counts the extension methods `unapply` that `ctx` sees, also those of the imports next to the
/// one that supplies the name.
fn extension_alternatives(t: &mut Typer<'_>, ctx: Ctx) -> usize {
    let mut alts = Vec::new();
    let found = t.find_ref_with(nme::UNAPPLY, false, extension_ctx(ctx), Some(&mut alts));
    found.ok().flatten().into_iter().chain(alts).map(|f| f.syms.len()).sum()
}

/// Whether extractor `qual`, `C` or `p.C`, refers to several methods taking explicit arguments,
/// as `New` imported from `tpd` with `def New(tpt: Tree)` and `def New(tp: Type)`, to one whose
/// eta-expansion has no `unapply`, or `C` to no term at all, as `Block` inside a class
/// inheriting only `type Block = Trees.Block[Int]`.
fn names_no_extractor(t: &mut Typer<'_>, qual: NodeId, ctx: Ctx) -> bool {
    let (prefix, name) = match *t.ast.tree(qual) {
        Tree::Ident { name } => (None, name),
        Tree::Select { qualifier, name } => (Some(qualifier), name),
        _ => return false,
    };
    let text = t.text(name.name).to_owned();
    let reported = t.diags.items.len();
    let (found, clean, _) = t.speculatively(|t| match prefix {
        None => t.find_ref(&text, false, ctx.with_mode(Mode::EXTRACTOR)),
        Some(p) => {
            let typed = t.typed(p, Pt::Any, ctx.with_mode(Mode::QUALIFIER));
            let tpe = t.tpd.tpe(typed);
            let tpe = t.widen_if_unstable(tpe);
            Ok(t.members_found(tpe, &text, false))
        }
    });
    let errors = has_errors_since(t, reported);
    t.retract_diags(reported);
    let Some(found) = found.ok().filter(|_| clean && !errors) else { return false };
    let Some(found) = found else { return prefix.is_none() };
    match *found.syms {
        [s] => t.takes_explicit_args(s) && !eta_may_extract(t, s, t.ast.span(qual), ctx),
        ref syms => syms.len() > 1 && syms.iter().all(|&s| t.takes_explicit_args(s)),
    }
}

/// Whether an implicit conversion or an extension method of an implicit value may give `qual`
/// a member `name`.
pub fn view_may_supply(t: &mut Typer<'_>, qual: TNodeId, name: &str, ctx: Ctx) -> bool {
    let reported = t.diags.items.len();
    let (found, clean, _) = t.speculatively(|t| t.viewed(qual, Goal::Member(name), ctx));
    t.retract_diags(reported);
    match found {
        Ok(None) if clean => false,
        Ok(Some(_)) => true,
        _ => {
            let site = t.u.widen(t.tpd.tpe(qual));
            let q = t.u.class_symbol(site);
            q.is_none_or(|q| t.may_view_to((q, site), name, ctx) != Some(false))
        }
    }
}
