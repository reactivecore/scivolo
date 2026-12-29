// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala

mod call_arg_views;
mod call_views;
pub(super) mod called_members;
mod closed_targets;
pub(super) mod conversions;
mod deepened;
mod extension_containers;
mod extension_or_view;
mod extension_views;
mod fallback;
mod goal;
mod inner_errors;
mod may_view;
pub(super) mod member_fits;
mod named_args;
mod open_views;
mod plain_args;
mod qualifier;
mod retried;
mod retyped_args;
pub(super) mod root_classes;
mod root_members;
mod shaped_args;
pub(super) mod view_kinds;
mod view_scope;
mod widened;

pub use call_arg_views::CallArg;
pub use goal::Goal;
pub use open_views::ViewProto;
pub use plain_args::is_plain_arg;
pub use qualifier::QualifierView;

use super::super::{Refusal, Typer};
use super::attempts::fitting;
use super::candidates::Candidate;
use super::eligibility::{Eligibility, Kind, Proto};
use super::ranking::{compare, most_specific};
use crate::ctx::{Ctx, Mode};
use crate::tpd::TNodeId;
use widened::{beats_widened, best_widened};

/// The refusal of a view search that finds an implicit value with an extension method where it
/// takes only a conversion.
const VALUE_EXTENSION: Refusal = Refusal::gap("extension method of an implicit value");
/// The refusal of a view search with several conversions none of which is most specific.
const AMBIGUOUS_VIEWS: Refusal = Refusal::gap("ambiguous implicit conversions");

/// What a view search found: a converted tree, or an implicit value with the extension method a
/// selection names.
pub enum Viewed {
    /// The tree with the conversion applied, as `BigInt(1)` for `1`.
    Converted(TNodeId),
    /// The implicit value whose extension method the selection calls, as `ops` for `"ab".twice`.
    Extension(Candidate),
}

/// One search for the implicit conversion of a tree, or for the implicit value whose extension
/// method a selection calls, as `1` becomes `BigInt(1)` or `"ab".twice` calls `ops.twice("ab")`
/// (dotty's `inferView`, `tryInsertImplicitOnQualifier`): the contextual implicits by nesting
/// level, then the implicit scope of the tree's type; the count of tries stays in
/// `Typer::history`, which nested searches share.
#[derive(Clone, Copy)]
pub struct ViewSearch<'a> {
    /// The tree to convert.
    tree: TNodeId,
    goal: Goal<'a>,
    ctx: Ctx,
}

impl Typer<'_> {
    /// Converts `tree` to fit `goal` by the implicit conversion the search selects, as `1` to
    /// `BigInt(1)` for an expected `BigInt`; `None` if none applies.
    pub fn converted(&mut self, tree: TNodeId, goal: Goal, ctx: Ctx) -> Result<Option<TNodeId>, Refusal> {
        match self.viewed(tree, goal, ctx)? {
            Some(Viewed::Converted(t)) => Ok(Some(t)),
            Some(Viewed::Extension(_)) => Err(VALUE_EXTENSION),
            None => Ok(None),
        }
    }

    /// Converts `tree` to fit `goal` by the implicit conversion the search selects, or finds the
    /// implicit value with the extension method a member goal names; `None` if neither applies or `ctx` has no views (dotty's
    /// `inferView`).
    pub fn viewed(&mut self, tree: TNodeId, goal: Goal, ctx: Ctx) -> Result<Option<Viewed>, Refusal> {
        if ctx.mode.is(Mode::NO_VIEWS) {
            return Ok(None);
        }
        ViewSearch::new(tree, goal, ctx).run(self)
    }
}

impl<'a> ViewSearch<'a> {
    fn new(tree: TNodeId, goal: Goal<'a>, ctx: Ctx) -> Self {
        ViewSearch { tree, goal, ctx }
    }

    /// Gives the test of the candidates for the tree and the goal.
    pub fn eligibility(&self, t: &Typer<'_>) -> Eligibility<'a> {
        Eligibility::new(Proto::View { from: t.tpd.tpe(self.tree), goal: self.goal, ctx: self.ctx })
    }

    /// Finds the conversion or extension container of the first group of candidates that gives
    /// one, of those eligible by their types (dotty tries no other: a conversion of `"a" | "b"` takes no
    /// `"a"`); within a group the only one, else the most specific, a conversion of the constant
    /// tree's own type above one of its widened type.
    fn run(self, t: &mut Typer<'_>) -> Result<Option<Viewed>, Refusal> {
        let (goal, ctx) = (self.goal, self.ctx);
        let from = t.zonk(t.tpd.tpe(self.tree));
        if let Goal::Conform(pt) = goal
            && (t.types().is_top_like(pt) || t.types().is_underspecified_arg(from))
        {
            return Ok(None);
        }
        let eligibility = self.eligibility(t);
        let contextual =
            t.contextual_implicits(ctx, &mut |t, c| eligibility.candidate_kind(t, c).is_eligible())?;
        let levels = contextual.len();
        let mut contextual = contextual.into_iter();
        let constant = t.constant_of_type(from).is_some();
        for _ in 0..=levels {
            let (group, containers) = match contextual.next() {
                Some(group) => (group, Vec::new()),
                None => {
                    let scope = self.scope(t, from)?;
                    (scope.implicits, scope.containers)
                }
            };
            let kinds: Vec<(Candidate, Kind)> =
                group.iter().map(|&c| (c, eligibility.candidate_kind(t, c))).collect();
            let conversions: Vec<Candidate> = kinds.iter().filter(|(_, k)| k.fits).map(|&(c, _)| c).collect();
            let mut names = Vec::new();
            let mut found = fitting(t, &conversions, |t, c| {
                names.push((c, false, t.fresh.counters()));
                self.try_conversion(t, c, false)
            })?;
            let mut widened = Vec::new();
            if constant {
                widened = fitting(t, &conversions, |t, c| {
                    names.push((c, true, t.fresh.counters()));
                    self.try_conversion(t, c, true)
                })?;
                widened.retain(|c| !found.contains(c));
            }

            found = match goal {
                Goal::Applied(name, proto) if !found.is_empty() => self.applying_to(t, found, name, proto),
                _ if self.is_ambiguous(t, &found) => self.deepened(t, found),
                _ => found,
            };
            if goal.member().is_some() {
                let mut extending: Vec<Candidate> =
                    kinds.iter().filter(|(_, k)| k.extends).map(|&(c, _)| c).collect();
                for c in containers.into_iter().filter(|c| !group.contains(c)) {
                    if eligibility.candidate_kind(t, c).extends {
                        extending.push(c);
                    }
                }
                if let Some(c) = self.extension_container(t, &extending)? {
                    found.retain(|&v| compare(t, v, c, ctx) != Some(-1));
                    widened.retain(|&v| compare(t, v, c, ctx) != Some(-1));
                    if found.is_empty() && widened.is_empty() {
                        return Ok(Some(Viewed::Extension(c)));
                    }
                    if !found.iter().chain(&widened).any(|&v| compare(t, v, c, ctx) == Some(1)) {
                        return Err(Refusal::gap(
                            "implicit conversion beside an extension method of an implicit value",
                        ));
                    }
                }
            }
            let winner = match (&found[..], &widened[..]) {
                ([], []) => continue,
                ([c], _) | ([], [c]) => *c,
                ([], _) => best_widened(t, &widened).ok_or(AMBIGUOUS_VIEWS)?,
                _ => most_specific(t, &found, ctx).ok_or(AMBIGUOUS_VIEWS)?,
            };
            if found.contains(&winner) && !beats_widened(t, winner, &widened) {
                return Err(AMBIGUOUS_VIEWS);
            }
            let widen = widened.contains(&winner);
            let after = t.fresh.counters();
            if let Some((_, _, before)) = names.into_iter().find(|&(c, w, _)| c == winner && w == widen) {
                t.fresh.reset_counters(before);
            }
            let converted = self.try_conversion(t, winner, widen);
            t.fresh.raise_counters(after);
            return Ok(Some(Viewed::Converted(converted?)));
        }
        Ok(None)
    }
}
