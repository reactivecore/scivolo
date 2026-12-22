// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Implicit arguments an outermost search finds missing or ambiguous (dotty's
//! `MissingImplicitArgument`).

use super::super::super::implicit_suppliers::Suppliers;
use super::super::super::{Refusal, Typer, errors};
use super::super::misfits::OTHER_ELEMENTS;
use super::super::unsettled::is_underspecified;
use super::ImplicitClause;
use super::found_candidate::inherited_and_visible;
use crate::tpd::TNodeId;
use crate::typer::refusal_errors::{AMBIGUOUS_GIVEN, MISSING_GIVEN};
use crate::typer::type_mismatch::UNSHOWN;
use names::nme;
use tasty::{SymbolId, TypeId};

const IMPLICIT_AMBIGUOUS: &str = "scala.annotation.implicitAmbiguous";

impl ImplicitClause {
    /// Reports that the outermost search for parameter `param` of type `formal` found no implicit
    /// and returns an error tree (dotty's `Implicits.missingArgMsg`): in dotty's words where
    /// `known_words` has them, else in plain ones, which `typeCheckErrors` does not list where
    /// they replace an `implicitNotFound` message.
    pub fn unsupplied(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> TNodeId {
        let formal = t.zonk(formal);
        let known = self.known_words(t, param, formal);
        let unshown = known.is_none() && self.has_unshown_message(t, param, formal);
        let text = known.or_else(|| self.plain_words(t, param, formal));
        let tree = self.report(t, text.unwrap_or_else(|| MISSING_GIVEN.text.to_owned()));
        if unshown {
            t.unlisted_messages();
        }
        tree
    }

    /// Reports that the outermost search for parameter `param` of type `formal` found two
    /// candidates, as `Nil.max` finds `Ordering.Short` and `Ordering.Int`, and returns an error
    /// tree; in plain words where dotty's are not known.
    pub fn ambiguous(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> TNodeId {
        let text = match t.history.ambiguity.is_some() {
            true => self.ambiguous_words(t, param, formal),
            false => self.no_best_words(t, param, formal),
        };
        self.report(t, text.unwrap_or_else(|| AMBIGUOUS_GIVEN.text.to_owned()))
    }

    /// Reports dotty's error for the mirror the outermost search synthesized whose expected type
    /// asks for other element types or labels (`Synthesizer.checkRefinement`), as
    /// `MirroredElemTypes mismatch, expected: (Int, String), found:  = (Int, Int).`, and returns an
    /// error tree; fails with `OTHER_ELEMENTS` where the error is not known.
    pub fn mismatched_mirror(&self, t: &mut Typer<'_>) -> Result<TNodeId, Refusal> {
        let text = t.history.mirror_mismatch.take().ok_or(OTHER_ELEMENTS)?;
        t.error_at(self.at, text);
        Ok(t.error_tree(t.tpd.span(self.tree)))
    }

    /// Reports `text` where dotty reports a missing argument of the clause and returns an error
    /// tree.
    fn report(&self, t: &mut Typer<'_>, text: String) -> TNodeId {
        t.error_at(self.at, errors::missing_implicit(text));
        t.error_tree(t.tpd.span(self.tree))
    }

    /// Determines dotty's words for the failed search: that the type is too unspecific, why a
    /// synthesis failed, how the candidates failed, else that none was found, with the import
    /// suggestions in the code of `typeChecks`; `None` where a type or the parameter's place may
    /// show otherwise.
    fn known_words(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<String> {
        let explained = self.too_unspecific(t, param, formal);
        let explained = explained.or_else(|| self.unsynthesized(t, param, formal));
        if let Some(text) = explained.or_else(|| self.negation_found(t, param, formal)) {
            return Some(text);
        }

        let suppliers = t.suppliers_of(formal, self.ctx.into());
        if let Some(s) = &suppliers
            && let Some(text) = self.candidates_failed(t, param, formal, s)
        {
            return Some(text);
        }
        if !t.is_fully_defined(formal) {
            return self.open_unsupplied(t, param, formal);
        }
        let text = self.missing_text(t, param, formal)?;
        let Some(s) = suppliers.filter(|_| t.checked_code.is_some()) else { return Some(text) };
        let seen = s.found.iter().filter(|&&(_, seen)| seen).map(|&(c, _)| c);
        let tried: Vec<SymbolId> = seen.chain(s.bounded.iter().copied()).collect();
        if tried.into_iter().any(|c| inherited_and_visible(t, c, self.ctx)) {
            return Some(text);
        }
        let (class, at) = (t.searched_class(formal), t.tpd.span(self.tree));
        let addendum = class.and_then(|c| t.import_suggestion_addendum((formal, c), (at, self.ctx), s.seen));
        Some(text + &addendum.unwrap_or_default())
    }

    /// Words that no best given of type `formal` was found for parameter `param`, where a search
    /// nested in it found two (dotty's `missingArgMsg` of an `AmbiguousImplicits` below the
    /// outermost search), with the `I found:` note of its one candidate where it is known; `None`
    /// where the parameter's place may show otherwise.
    fn no_best_words(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<String> {
        let plain = self.plain_words(t, param, formal)?;
        let headline = plain.replacen("No given instance", "No best given instance", 1);
        let failed = self.one_candidate(t, formal).and_then(|s| self.failed_tree(t, s, formal));
        Some(match failed {
            Some(f) => format!("{headline}.\nI found:\n\n    {}\n\nBut {}.", f.shown(), f.reason),
            None => headline,
        })
    }

    /// Determines how the candidates of `suppliers` failed for `formal`, as dotty shows it after
    /// `I found:`: the one candidate, else the one with the largest tree.
    fn candidates_failed(
        &self,
        t: &mut Typer<'_>,
        param: &str,
        formal: TypeId,
        suppliers: &Suppliers,
    ) -> Option<String> {
        if suppliers.suggested || suppliers.convertible || !t.is_fully_defined(formal) {
            return None;
        }
        match (&suppliers.found[..], &suppliers.bounded[..]) {
            (&[(s, true)], []) => self
                .candidate_unsupplied(t, param, formal, s)
                .or_else(|| self.candidate_mismatched(t, param, formal, s)),
            (&[], &[s]) => self.candidate_mismatched(t, param, formal, s),
            _ => self.largest_failure(t, param, formal, suppliers),
        }
    }

    /// Words that no given of type `formal` was found for parameter `param`, the type as the
    /// printer shows it and the method without its owner, an `apply`, as of a context function,
    /// left out; `None` where the type shows as no Scala type.
    fn plain_words(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<String> {
        let shown = self.formal_shown(t, formal).unwrap_or_else(|| t.u.show_user(formal));
        if !t.is_fully_defined(formal) && shown.contains('?') || UNSHOWN.iter().any(|u| shown.contains(u)) {
            return None;
        }
        let param = match param.contains('$') {
            true => "a context parameter".to_owned(),
            false => format!("parameter {param}"),
        };
        let method = self.meth.map(|m| t.u.symbol(m).name.clone());
        let method = method.filter(|n| n != nme::APPLY && !n.contains(['$', '<']));
        let method = method.map(|n| format!(" of method {n}")).unwrap_or_default();
        Some(format!("No given instance of type {shown} was found for {param}{method}"))
    }

    /// Words that no search was attempted for parameter `param` of type `formal`, `Any` or
    /// `AnyRef`, as for `implicitly[Any]` (dotty's `TooUnspecific`).
    fn too_unspecific(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<String> {
        if !t.is_fully_defined(formal) || !is_underspecified(&mut t.types(), formal) {
            return None;
        }
        let (place, shown) = (self.place(t, param)?, t.message_text(formal)?);
        Some(format!(
            "No implicit search was attempted for {place}\nsince the expected type {shown} is not specific enough"
        ))
    }

    /// Determines dotty's words for the two candidates found for parameter `param` of type
    /// `formal`; `None` where dotty may word the message otherwise.
    fn ambiguous_words(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<String> {
        let (a, b) = t.history.ambiguity.take()?;
        let place = self.place(t, param)?;
        let (a, b) = (candidate_shown(t, a.sym)?, candidate_shown(t, b.sym)?);
        let shown = self.formal_shown(t, formal)?;
        Some(errors::ambiguous_givens(&a, &b, &shown, &place))
    }

    /// `formal` as dotty's message shows it, the type variables of the method's type parameters
    /// that are still open shown by those parameters' names: `Ordering[B]`.
    fn formal_shown(&self, t: &mut Typer<'_>, formal: TypeId) -> Option<String> {
        let formal = t.types().zonk(formal);
        if t.types().open_vars(formal).is_empty() {
            return t.plain_text(formal);
        }
        let named = self.named_vars(t, formal)?;
        t.plain_text(named.checked)?;
        Some(t.u.show_user(named.shown)).filter(|text| !text.contains(['<', '?']))
    }
}

/// Candidate `sym` as dotty's `showLocated` shows it: `object Short in object Ordering`; `None`
/// if it carries an `implicitAmbiguous` message or its owner is shown otherwise.
pub fn candidate_shown(t: &mut Typer<'_>, sym: SymbolId) -> Option<String> {
    if t.u.is_annotated(sym, IMPLICIT_AMBIGUOUS) {
        return None;
    }
    let s = t.u.symbol(sym);
    let (name, owner) = (s.name.clone(), s.owner?);
    let shown = match t.u.is_module(sym) {
        true => format!("object {name}"),
        false => t.syms.described(t.u, sym),
    };
    let location = t.location(owner).filter(|l| !l.is_empty())?;
    Some(format!("{shown}{location}"))
}
