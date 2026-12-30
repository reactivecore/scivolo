// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala

mod call_arg_views;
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
mod ranked;
mod retried;
mod retyped_args;
pub(super) mod root_classes;
mod root_members;
mod shaped_args;
pub(super) mod view_kinds;
mod view_scope;

pub use call_arg_views::CallArg;
pub use goal::Goal;
pub use open_views::ViewProto;
pub use plain_args::{is_plain_arg, is_retypable_arg};
pub use qualifier::QualifierView;

use super::super::{Refusal, Typer};
use super::eligibility::{Eligibility, Proto};
use super::misfits::TOO_UNSPECIFIC;
use super::search::AMBIGUOUS;
use super::unsettled::is_underspecified;
use crate::ctx::{Ctx, Mode};
use crate::tpd::TNodeId;
use deepened::Deepened;
use names::nme;

/// The refusal of a view search that finds an implicit value with an extension method where it
/// takes only a conversion.
const VALUE_EXTENSION: Refusal = Refusal::gap("extension method of an implicit value");
/// The refusal of a view search with several conversions none of which is most specific.
const AMBIGUOUS_VIEWS: Refusal = Refusal::gap("ambiguous implicit conversions");

/// What a view search found: a converted tree, or a container of the extension method a selection
/// names.
pub enum Viewed {
    /// The tree with the conversion applied, as `BigInt(1)` for `1`.
    Converted(TNodeId),
    /// The implicit value or companion object whose extension method the selection calls, as `ops`
    /// for `"ab".twice`, with its implicit arguments.
    Extension(TNodeId),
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
    /// implicit value with the extension method a member goal names; `None` if neither applies,
    /// `ctx` has no views or the member is a constructor (dotty's `inferView`,
    /// `tryExtensionOrConversion`).
    pub fn viewed(&mut self, tree: TNodeId, goal: Goal, ctx: Ctx) -> Result<Option<Viewed>, Refusal> {
        if ctx.mode.is(Mode::NO_VIEWS) || goal.member() == Some(nme::CONSTRUCTOR) {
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

    /// Finds the best conversion or extension container (`ranked`); where the search is ambiguous
    /// searches again, looking at one more part of the goal (`Deepened`), until there is no more
    /// (dotty's `inferImplicit`). A conversion to a type whose implicit argument is ambiguous is an
    /// error; two views none of which ranks above the other are refused.
    fn run(self, t: &mut Typer<'_>) -> Result<Option<Viewed>, Refusal> {
        let from = t.zonk(t.tpd.tpe(self.tree));
        if let Goal::Conform(pt) = self.goal
            && (t.types().is_top_like(pt)
                || is_underspecified(&mut t.types(), pt)
                || t.types().is_underspecified_arg(from))
        {
            return Ok(None);
        }
        let mut deepened = Deepened::new();
        loop {
            t.history.ambiguity = None;
            let failure = match self.ranked(t, from, &deepened) {
                Err(failure @ (AMBIGUOUS | TOO_UNSPECIFIC)) => failure,
                found => return found,
            };
            let nested = failure == AMBIGUOUS && t.history.ambiguity.is_none();
            let failure = if nested && self.goal.member().is_none() { AMBIGUOUS } else { AMBIGUOUS_VIEWS };
            deepened = deepened.deeper(t, self.goal).ok_or(failure)?;
        }
    }
}
