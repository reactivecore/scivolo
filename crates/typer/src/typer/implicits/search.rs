// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Searching an implicit argument of a type (dotty's `inferImplicitArg`, `ImplicitSearch`, `isCoherent`):
//! the contextual implicits by nesting level, then the implicit scope, then synthesis; within
//! one group a unique winner or the most specific one, for a `CanEqual` the first success. A
//! candidate that does not fit is skipped; any other failure of a candidate fails the search.

use super::super::Typer;
use super::super::refusal::Refusal;
use super::super::refusal_errors::AMBIGUOUS_GIVEN;
use super::attempts::BestFirst;
use super::candidates::Candidate;
use super::eligibility::{Eligibility, Proto};
use super::history::emitted;
use super::misfits::{NOT_FOUND, OTHER_TYPE};
use super::not_given::not_given_arg;
use super::rank::{fitting, in_eligible_order};
use super::unsettled::{
    any_open_constructor, constructor_vars, determined, is_underspecified, var_upper_bound,
};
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
/// The refusal of a nested search for an underspecified type (dotty's `TooUnspecific`).
const NESTED_UNDERSPECIFIED: Refusal = Refusal::gap("nested implicit search of an underspecified type");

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
        let constructors = constructor_vars(t.u, formal);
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
        if found.is_ok() && any_open_constructor(&t.constraint, &constructors) {
            return Err(Refusal::gap(
                "higher-kinded type variable left without lower bound by an implicit search",
            ));
        }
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
            return Err(if self.depth == 0 { NOT_FOUND } else { NESTED_UNDERSPECIFIED });
        }
        self.coherent = t.types().class_args(pt, CAN_EQUAL).is_some();
        let eligibility = Eligibility::new(Proto::Value(pt));
        let contextual =
            t.contextual_implicits(ctx, &mut |t, c| eligibility.candidate_kind(t, c).is_eligible())?;
        let levels = contextual.len();
        let mut contextual = contextual.into_iter();
        for _ in 0..=levels {
            let mut group = match contextual.next() {
                Some(group) => group,
                None => self.scope_implicits(t)?,
            };
            group.retain(|c| !self.ignored.contains(&c.sym));
            let group = eligibility.eligible(t, &group);
            if let Some(found) = self.in_group(t, group)? {
                return Ok(found);
            }
        }
        if !self.synthesizes {
            return Err(NOT_FOUND);
        }
        match t.synthesized(pt, self.at, ctx, self.depth)? {
            Some(tree) => Ok(tree),
            None => Err(NOT_FOUND),
        }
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

    /// The argument the candidates of one group give, `None` to go on with the next group: for a
    /// `CanEqual` the first that succeeds, else the best.
    fn in_group(&self, t: &mut Typer<'_>, group: Vec<Candidate>) -> Result<Option<TNodeId>, Refusal> {
        if self.coherent {
            let ordered = in_eligible_order(t, &group);
            return self.first_fitting(t, &ordered);
        }
        let mut group = match group[..] {
            [_] => group,
            _ => fitting(t, &group, |t, c| self.tried(t, c, true))?,
        };
        match self.best_first(t, &group)? {
            BestFirst::Found(tree) => return Ok(Some(tree)),
            BestFirst::Failed(best) => group.retain(|&c| c != best),
            BestFirst::Skipped => {}
        }
        let ranked = self.ranked(t, &group)?;
        let Some(winner) = ranked.winner else { return Ok(None) };
        self.tried(t, winner, false).map(Some)
    }
}
