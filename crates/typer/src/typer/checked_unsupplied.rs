//! Implicit arguments no implicit supplies in the code of `typeChecks`, and whether
//! `typeCheckErrors` lists dotty's message for them.

use super::Typer;
use super::implicits::not_given_arg;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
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
    /// holds but for an implicit of an object dotty's message suggests to import, with that
    /// suggestion where `import_suggestion_addendum` knows it; unlisted where an implicit of
    /// `ctx` may be converted to `formal` while one is suggested, an implicit fits but for the
    /// bounds of its type parameters, or the one candidate fails on its `NotGiven` argument
    /// (`negation_given`), whose messages dotty words otherwise.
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
        let suppliers = self.suppliers(formal, c, ctx)?;
        match suppliers.found[..] {
            [] if !suppliers.bounded.is_empty() || suppliers.suggested && suppliers.convertible => {
                Some(Listing::Unlisted)
            }
            [] if !suppliers.suggested => Some(Listing::Listed(String::new())),
            [] => {
                let at = self.tpd.span(meth_tree.1);
                let addendum = self.import_suggestion_addendum((formal, c), (at, ctx), suppliers.seen);
                Some(addendum.map_or(Listing::Unlisted, Listing::Listed))
            }
            [(s, true)] if self.negation_given(s, meth_tree.1, ctx) => Some(Listing::Unlisted),
            _ => None,
        }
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
