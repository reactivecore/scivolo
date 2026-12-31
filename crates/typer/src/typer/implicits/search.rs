// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Searching an implicit argument of a type (dotty's `inferImplicitArg`, `ImplicitSearch`, `isCoherent`):
//! the contextual implicits by nesting level, then the implicit scope, then synthesis.

use super::super::Typer;
use super::super::refusal::Refusal;
use super::super::refusal_errors::AMBIGUOUS_GIVEN;
use super::candidates::Candidate;
use super::eligibility::{Eligibility, Proto};
use super::history::emitted;
use super::misfits::{NOT_FOUND, OTHER_TYPE, TOO_UNSPECIFIC};
use super::not_given::not_given_arg;
use super::rank::{Found, Ranking, best_of};
use super::unsettled::{determined, is_underspecified, var_upper_bound};
use crate::ctx::Ctx;
use crate::defn::CAN_EQUAL;
use crate::tpd::TNodeId;
use syntax::ast::Span;
use tasty::{SymbolId, TypeId};

/// How deep implicit arguments of implicit arguments may nest. Temporary: dotty has no such
/// limit; it stands in for the divergence cases the check misses until #147 ports them.
const MAX_DEPTH: u32 = 64;
/// The failure of a search that finds several candidates, none ranking above the others.
pub const AMBIGUOUS: Refusal =
    Refusal::dotty_error("ambiguous implicit arguments").reported_as(AMBIGUOUS_GIVEN);
/// The refusal of a nested search whose contextual implicits fail as `TOO_UNSPECIFIC` and those of
/// the implicit scope otherwise, where dotty takes the failure of the larger tree.
const LARGER_FAILURE: Refusal = Refusal::gap("nested implicit search that fails in two ways");

/// One search of an implicit argument (dotty's `ImplicitSearch`); the searches in progress and
/// the by-name dictionary stay in `Typer::history`, which nested searches share.
pub struct ImplicitSearch {
    /// The type searched for, without its by-name, its determined type variables instantiated.
    pub pt: TypeId,
    pub by_name: bool,
    pub at: Span,
    pub ctx: Ctx,
    /// How deep the search nests in implicit arguments of implicit arguments.
    pub depth: u32,
    /// The candidates the search leaves out.
    ignored: Vec<SymbolId>,
    /// Whether the search is for a `CanEqual` (dotty's `isCoherent`).
    coherent: bool,
    /// Whether the search may end by synthesizing an argument of type `pt`.
    pub synthesizes: bool,
}

impl Typer<'_> {
    /// An implicit argument of type `pt` at `at` in `ctx`, with the dictionary of its by-name
    /// implicits if the search is outermost; the constraint knows the search is in progress.
    pub fn implicit_arg(&mut self, pt: TypeId, at: Span, ctx: Ctx, depth: u32) -> Result<TNodeId, Refusal> {
        ImplicitSearch::new(pt, at, ctx, depth, Vec::new()).run(self)
    }

    /// `implicit_arg` of an outermost search that leaves out the candidates `ignored`.
    pub fn implicit_arg_ignoring(
        &mut self,
        (pt, ignored): (TypeId, &[SymbolId]),
        at: Span,
        ctx: Ctx,
    ) -> Result<TNodeId, Refusal> {
        ImplicitSearch::new(pt, at, ctx, 0, ignored.to_vec()).run(self)
    }
}

impl ImplicitSearch {
    /// Creates the search of `pt` at `at` in `ctx`, `depth` deep, that leaves out `ignored`.
    pub fn new(pt: TypeId, at: Span, ctx: Ctx, depth: u32, ignored: Vec<SymbolId>) -> Self {
        ImplicitSearch { pt, by_name: false, at, ctx, depth, ignored, coherent: false, synthesizes: true }
    }

    /// Runs the search, its argument emitted if it is outermost.
    pub fn run(mut self, t: &mut Typer<'_>) -> Result<TNodeId, Refusal> {
        let (formal, at, ctx) = (self.pt, self.at, self.ctx);
        let outermost = t.history.is_outermost();
        t.u.profile.counters.implicit_searches += 1;
        if outermost {
            t.history.ambiguity = None;
        }
        t.constraint.enter_search();
        let found = match var_upper_bound(&mut t.types(), formal) {
            Some(hi) => {
                self.pt = hi;
                self.search(t).and_then(|tree| {
                    let tpe = t.tpd.tpe(tree);
                    if t.types().conforms(tpe, formal) { Ok(tree) } else { Err(OTHER_TYPE) }
                })
            }
            None => self.search(t),
        };
        t.constraint.leave_search();
        let found = match found {
            Err(TOO_UNSPECIFIC | LARGER_FAILURE) if self.depth == 0 => Err(NOT_FOUND),
            found => found,
        };
        if outermost { emitted(t, found, at, ctx) } else { found }
    }

    /// The argument of the first group of candidates that gives one, else a synthesized one.
    fn search(&mut self, t: &mut Typer<'_>) -> Result<TNodeId, Refusal> {
        if let Some(r) = t.u.by_name(self.pt) {
            (self.pt, self.by_name) = (r, true);
        }
        self.pt = determined(&mut t.types(), self.pt);
        let (pt, ctx) = (self.pt, self.ctx);
        if self.depth > MAX_DEPTH {
            return Err(Refusal::gap("implicit search too deep"));
        }
        if let Some(found) = self.recursive_ref(t)? {
            return Ok(found);
        }
        if let Some(negated) = not_given_arg(&mut t.types(), pt) {
            return self.not_given(t, negated);
        }
        t.refuse_witness(pt)?;
        if is_underspecified(&mut t.types(), pt) {
            return Err(TOO_UNSPECIFIC);
        }
        self.coherent = t.types().class_args(pt, CAN_EQUAL).is_some();
        if let Some(found) = self.among_candidates(t)? {
            return Ok(found.tree);
        }
        if !self.synthesizes {
            return Err(NOT_FOUND);
        }
        t.synthesized(pt, self.at, ctx, self.depth)?.ok_or(NOT_FOUND)
    }

    /// Finds the best of the contextual implicits of the innermost level that has one, else of the
    /// implicit scope, where a search goes on at once after a candidate `TOO_UNSPECIFIC` to try;
    /// `None` if none fits (dotty's `searchImplicit`).
    fn among_candidates(&self, t: &mut Typer<'_>) -> Result<Option<Found>, Refusal> {
        let eligibility = Eligibility::new(Proto::Value(self.pt));
        let contextual =
            t.contextual_implicits(self.ctx, &mut |t, c| eligibility.candidate_kind(t, c).is_eligible())?;
        let mut unspecific = false;
        for group in contextual {
            let group = self.eligible(t, group);
            match best_of(t, self, &group) {
                Ok(None) => {}
                Err(TOO_UNSPECIFIC) => {
                    unspecific = true;
                    break;
                }
                found => return found,
            }
        }

        let scope = self.scope_implicits(t)?;
        let scope = self.eligible(t, scope);
        match best_of(t, self, &scope)? {
            None if unspecific && !scope.is_empty() => Err(LARGER_FAILURE),
            None if unspecific => Err(TOO_UNSPECIFIC),
            found => Ok(found),
        }
    }

    /// The candidates of `group` that are eligible and not ignored.
    fn eligible(&self, t: &mut Typer<'_>, mut group: Vec<Candidate>) -> Vec<Candidate> {
        group.retain(|c| !self.ignored.contains(&c.sym));
        Eligibility::new(Proto::Value(self.pt)).eligible(t, &group)
    }

    /// The implicits of the implicit scope of the type searched that are eligible outside the
    /// opaque types around the search.
    fn scope_implicits(&self, t: &mut Typer<'_>) -> Result<Vec<Candidate>, Refusal> {
        let mut scope = t.implicit_scope(self.pt)?;
        let eligibility = Eligibility::new(Proto::Value(self.pt));
        if t.within_opaques(self.ctx.owner) {
            scope.retain(|&c| {
                t.eligible_in_scope(c, None, &mut |t, c| eligibility.candidate_kind(t, c).is_eligible())
            });
        }
        Ok(scope)
    }
}

impl Ranking for ImplicitSearch {
    fn ctx(&self) -> Ctx {
        self.ctx
    }

    fn is_coherent(&self) -> bool {
        self.coherent
    }

    fn diverging(&self, t: &mut Typer<'_>, c: Candidate) -> Result<bool, Refusal> {
        self.diverges(t, c)
    }

    fn attempt(&self, t: &mut Typer<'_>, cand: Candidate) -> Result<Found, Refusal> {
        Ok(Found { cand, tree: self.tried(t, cand)?, extension: false })
    }
}
