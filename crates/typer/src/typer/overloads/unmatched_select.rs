// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala

use super::Resolution;
use super::errors::decided;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use crate::typer::implicits::Goal;
use crate::typer::refusal_errors::NO_MATCHING_OVERLOAD;
use crate::typer::{Pt, Typer};
use names::nme;
use syntax::ast::NodeId;
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// Reports `NoMatchingOverload` for selection `id` from `qual` of methods `syms`, members of
    /// `prefix` named `name`, none of which takes the arguments of `pt`, as `new A().f(true)`
    /// among `def f(x: Int)` and `def f(x: String)`, and returns an error tree: dotty's text where
    /// `overload_error` shows it, else a plain one (dotty's `adaptOverloaded` once
    /// `tryInsertImplicitOnQualifier` finds nothing). `None`, the refusal kept, where dotty may
    /// type the call otherwise: an extension method `name` is visible, an implicit conversion or
    /// a given extension method gives `qual` a member `name`, that search is refused, `qual`'s type
    /// has type variables, or a later argument clause, the arguments' tuple or a value's `apply`
    /// may decide the alternative; also for an extractor's `unapply` or `unapplySeq` (dotty's
    /// `typedUnApply`).
    pub fn unmatched_select(
        &mut self,
        id: NodeId,
        qual: TNodeId,
        (syms, prefix): (&[SymbolId], TypeId),
        name: &str,
        (pt, ctx): (Pt, Ctx),
    ) -> Option<TNodeId> {
        let Pt::Fun(proto) = pt else { return None };
        if name == nme::UNAPPLY
            || name == nme::UNAPPLY_SEQ
            || self.unusable_for_inference(pt)
            || !decided(self, proto, syms, false)
            || viewable(self, qual, name, ctx)
        {
            return None;
        }

        let resolution = Resolution { prefix: Some(prefix), pt, ctx, member: None, tupling: true };
        let listed = resolution.overload_error(self, id, syms, None);
        Some(listed.unwrap_or_else(|| self.error(id, NO_MATCHING_OVERLOAD.message())))
    }
}

/// Checks whether a conversion of `qual` or an extension method may stand for its member `name`
/// (dotty's `tryExtensionOrConversion`): `true` unless `qual`'s type has no type variables, no
/// extension method `name` is visible and the view search for a member `name` surely finds
/// nothing.
fn viewable(t: &mut Typer<'_>, qual: TNodeId, name: &str, ctx: Ctx) -> bool {
    let tpe = t.tpd.tpe(qual);
    if !t.is_fully_defined(tpe) || t.extension_visible(name, ctx) {
        return true;
    }
    let (found, clean, _) = t.speculatively(|t| t.viewed(qual, Goal::Member(name), ctx));
    !clean || !matches!(found, Ok(None))
}
