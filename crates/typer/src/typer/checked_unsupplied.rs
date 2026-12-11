//! Implicit arguments no implicit supplies in the code of `typeChecks`, and whether
//! `typeCheckErrors` lists dotty's message for them.

use super::Typer;
use super::implicits::candidates::Candidate;
use super::implicits::not_given_arg;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::Span;
use tasty::{SymbolId, TypeId};

/// Whether `typeCheckErrors` lists dotty's message of a missing implicit argument.
pub enum Listing {
    /// Listed, with the addendum of dotty's import suggestions after it, `""` for none.
    Listed(String),
    Unlisted,
}

impl Typer<'_> {
    /// Determines whether no implicit supplies `formal` in the code of `typeChecks`, and if so
    /// whether `typeCheckErrors` may list dotty's message for it: listed where `unsuppliable`
    /// holds but for an implicit of an object dotty's message suggests to import, with the
    /// addendum `import_suggestion_addendum` determines; unlisted where that refuses, where an
    /// implicit of `ctx` may be converted to `formal` while one is suggested, an implicit may fit but for the
    /// bounds of its type parameters (while one is suggested: unless `none_fits`), or the one
    /// candidate fails on its `NotGiven` argument (`negation_given`), whose messages dotty words
    /// otherwise.
    pub fn unsupplied_in_checked_code(
        &mut self,
        formal: TypeId,
        meth_tree: (Option<SymbolId>, TNodeId),
        ctx: Ctx,
    ) -> Option<Listing> {
        if self.checked_code.is_none() || !self.searched_for_unsupplied(formal, meth_tree, ctx) {
            return None;
        }
        let c = self.searched_class(formal)?;
        let suppliers = self.suppliers(formal, c, ctx.into())?;
        let at = self.tpd.span(meth_tree.1);
        match suppliers.found[..] {
            [] if !suppliers.suggested && !suppliers.bounded.is_empty() => Some(Listing::Unlisted),
            [] if suppliers.suggested
                && (suppliers.convertible || !self.none_fits(&suppliers.bounded, formal, (at, ctx))) =>
            {
                Some(Listing::Unlisted)
            }
            [] => {
                let addendum = self.import_suggestion_addendum((formal, c), (at, ctx), suppliers.seen);
                Some(match addendum {
                    Some(a) if a.is_empty() || !suppliers.convertible => Listing::Listed(a),
                    _ => Listing::Unlisted,
                })
            }
            [(s, true)] if self.negation_given(s, meth_tree.1, ctx) => Some(Listing::Unlisted),
            _ => None,
        }
    }

    /// Whether no candidate of the context or of the implicit scope among `bounded` has a type
    /// that fits `formal` at `at` in `ctx`, as `genericMapWrites[V, M[A, B] <: Map[A, B]]:
    /// OWrites[M[String, V]]` for `OWrites[Int]`: dotty never tries those and words its message
    /// as if they were not there.
    fn none_fits(&mut self, bounded: &[SymbolId], formal: TypeId, (at, ctx): (Span, Ctx)) -> bool {
        let Ok(visible) = self.contextual_implicits(ctx, &mut |_, _| true) else { return false };
        let Ok(scope) = self.implicit_scope(formal) else { return false };
        let candidates: Vec<Candidate> =
            visible.into_iter().flatten().chain(scope).filter(|c| bounded.contains(&c.sym)).collect();
        candidates.into_iter().all(|c| self.candidate_passes((formal, c), (at, ctx), true) == Some(false))
    }

    /// Whether candidate `s`, a monomorphic given or implicit method, takes a `NotGiven[X]` first
    /// whose `X` an implicit of `ctx` supplies at `tree`, as `given (using NotGiven[Ox]): Scope`
    /// inside `supervised { ... }`, which gives an `Ox`: the candidate cannot supply its type.
    fn negation_given(&mut self, s: SymbolId, tree: TNodeId, ctx: Ctx) -> bool {
        let info = self.u.info(s);
        let Some(m) = self.u.method(info).filter(|m| m.implicit) else { return false };
        let Some(&first) = m.param_types().first() else { return false };
        let Some(negated) = not_given_arg(&mut self.types(), first) else { return false };
        if !self.is_fully_defined(negated) {
            return false;
        }
        let at = self.tpd.span(tree);
        matches!(self.implicit_exists(negated, at, ctx, 1), Ok(true))
    }
}
