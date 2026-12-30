// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Trying and ranking the conversions and extension containers of a view search (dotty's
//! `searchImplicit` and `typedImplicit` for a `ViewProto`).

use super::super::super::{Refusal, Typer, state::TyperMark};
use super::super::candidates::Candidate;
use super::super::eligibility::Kind;
use super::super::misfits::{CONVERSION_TO_OTHER_TYPE, NOT_CONVERSION, OTHER_TYPE, TOO_UNSPECIFIC};
use super::super::rank::{Found, Ranking, best_of};
use super::super::search::AMBIGUOUS;
use super::deepened::Deepened;
use super::member_fits::member_applies;
use super::{AMBIGUOUS_VIEWS, Goal, ViewSearch, Viewed};
use crate::ctx::Ctx;
use tasty::TypeId;

/// The candidates of one group with what each may serve for.
struct RankedViews<'a> {
    search: ViewSearch<'a>,
    deepened: &'a Deepened,
    kinds: Vec<(Candidate, Kind)>,
}

impl<'a> ViewSearch<'a> {
    /// Finds the best conversion or extension container among the contextual implicits of the
    /// innermost level that has one, else in the implicit scope of `from`, the tree's type, of the
    /// goal's type and of the types of the arguments looked at; only the changes of the one found
    /// remain. A candidate `TOO_UNSPECIFIC` to try ends the search of the contextual ones.
    pub fn ranked(
        self,
        t: &mut Typer<'_>,
        from: TypeId,
        deepened: &'a Deepened,
    ) -> Result<Option<Viewed>, Refusal> {
        let eligibility = self.eligibility(t);
        let contextual =
            t.contextual_implicits(self.ctx, &mut |t, c| eligibility.candidate_kind(t, c).is_eligible())?;
        let mut unspecific = false;
        for group in contextual {
            match self.best_view(t, group, deepened) {
                Ok(None) => {}
                Err(TOO_UNSPECIFIC) => {
                    unspecific = true;
                    break;
                }
                found => return found,
            }
        }

        let scope = self.scope(t, from, deepened.arg_types())?;
        let mut group = scope.containers;
        for c in scope.implicits {
            if !group.contains(&c) {
                group.push(c);
            }
        }
        match self.best_view(t, group, deepened)? {
            None if unspecific => Err(TOO_UNSPECIFIC),
            found => Ok(found),
        }
    }

    /// Finds the best of the eligible candidates of `group`.
    fn best_view(
        self,
        t: &mut Typer<'_>,
        group: Vec<Candidate>,
        deepened: &'a Deepened,
    ) -> Result<Option<Viewed>, Refusal> {
        let eligibility = self.eligibility(t);
        let mut kinds: Vec<(Candidate, Kind)> =
            group.into_iter().map(|c| (c, eligibility.candidate_kind(t, c))).collect();
        kinds.retain(|(_, k)| k.is_eligible());
        let group: Vec<Candidate> = kinds.iter().map(|&(c, _)| c).collect();
        let found = best_of(t, &RankedViews { search: self, deepened, kinds }, &group)?;
        Ok(found.map(|f| if f.extension { Viewed::Extension(f.tree) } else { Viewed::Converted(f.tree) }))
    }
}

impl Ranking for RankedViews<'_> {
    fn ctx(&self) -> Ctx {
        self.search.ctx
    }

    /// Tries `c` as a conversion or as the container of the extension method the goal names; one
    /// that serves as either is an extension container unless it converts the tree too, which is
    /// an error.
    fn attempt(&self, t: &mut Typer<'_>, c: Candidate) -> Result<Found, Refusal> {
        let kind = self.kinds.iter().find(|&&(k, _)| k == c).map_or(Kind::default(), |&(_, k)| k);
        if !kind.extends {
            return self.conversion(t, c);
        }
        if !kind.fits {
            return self.extension(t, c);
        }

        let before = TyperMark::trial(t);
        let extension = self.extension(t, c);
        if before.reports.refused(t) || extension.is_err_and(|r| !r.is_misfit()) {
            before.commit();
            return extension;
        }
        if extension.is_err() || before.reports.failed(t) {
            before.abandon(t);
            return self.conversion(t, c);
        }
        let extended = before.park(t);
        let before = TyperMark::trial(t);
        let conversion = self.conversion(t, c);
        if before.reports.refused(t) {
            before.commit();
            return conversion;
        }
        let converts = conversion.is_ok() && !before.reports.failed(t);
        before.abandon(t);
        if converts {
            return Err(OTHER_TYPE);
        }
        extended.resume(t);
        extension
    }

    fn compare_extensions(&self, t: &mut Typer<'_>, a: &Found, b: &Found) -> Result<i32, Refusal> {
        self.search.compare_methods(t, a.cand, b.cand)
    }
}

impl RankedViews<'_> {
    /// Converts the tree by `c`, its result matched with the goal as far as it is looked at.
    fn conversion(&self, t: &mut Typer<'_>, c: Candidate) -> Result<Found, Refusal> {
        let (goal, ctx) = (self.search.goal, self.search.ctx);
        let tree = self.search.try_conversion(t, c)?;
        let fits = match goal {
            Goal::Applied(name, proto) => Some(member_applies(t, tree, name, proto, ctx)),
            _ if !self.deepened.is_deep() => Some(true),
            _ => {
                let tried = t.explored(|t| self.deepened.fits(t, (c, tree), goal, ctx));
                tried.result.filter(|_| tried.clean)
            }
        };
        match fits {
            Some(true) => Ok(Found { cand: c, tree, extension: false }),
            Some(false) => Err(CONVERSION_TO_OTHER_TYPE),
            None => Err(AMBIGUOUS_VIEWS),
        }
    }

    /// Applies `c`, a container of the extension method the goal names, to its implicit arguments.
    fn extension(&self, t: &mut Typer<'_>, c: Candidate) -> Result<Found, Refusal> {
        let name = self.search.goal.member().ok_or(NOT_CONVERSION)?;
        if let Goal::Call(_, proto) = self.search.goal
            && self.deepened.takes_result()
            && !t.protos[proto].using
            && !self.search.call_result_fits(t, c, name, proto)
        {
            return Err(OTHER_TYPE);
        }
        let tree = self.search.fitting_container(t, c, name)?;
        if self.deepened.is_deep()
            && let Goal::Typed(_, pt) = self.search.goal
            && !self.search.extension_result_fits(t, tree, name, pt)?
        {
            return Err(OTHER_TYPE);
        }
        Ok(Found { cand: c, tree, extension: true })
    }
}

/// Turns failure `r` of an implicit argument of a value a member is selected from, the extension method
/// of a container or the `apply` of a `Conversion`, into a misfit if it is ambiguous; one of an
/// `implicit def` or of the extension method itself stays ambiguous (dotty's `typedImplicit`, where
/// the type of the selection hides the failure).
pub fn within_selection(r: Refusal) -> Refusal {
    match r {
        AMBIGUOUS | TOO_UNSPECIFIC => OTHER_TYPE,
        r => r,
    }
}
