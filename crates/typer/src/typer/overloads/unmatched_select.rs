// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala

use super::Resolution;
use super::errors::decided;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use crate::typer::implicits::Goal;
use crate::typer::mismatch_args::CallArg;
use crate::typer::refusal_errors::NO_MATCHING_OVERLOAD;
use crate::typer::{Pt, Refusal, Typer};
use names::nme;
use syntax::ast::{NodeId, Tree};
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// Reports `NoMatchingOverload` for selection `id` from `qual` of methods `syms`, members of
    /// `prefix` named `name`, none of which takes the arguments of `pt` (refusal `what`), as
    /// `new A().f(true)` among `def f(x: Int)` and `def f(x: String)`, and returns an error tree:
    /// dotty's text where `overload_error` shows it, else a plain one (dotty's `adaptOverloaded`
    /// once `tryInsertImplicitOnQualifier` finds nothing). Refuses where dotty may type the call
    /// otherwise: an extractor's `unapply` or `unapplySeq` (dotty's `typedUnApply`), a later
    /// argument clause, the arguments' tuple or a value's `apply` that may decide the alternative,
    /// or a view search for a member `name` that finds one or is unsure; without reporting the
    /// refusal as dotty's error where an extension method or an implicit conversion may give
    /// `qual` a member `name` that takes the arguments, as an extension method in the companion
    /// of `qual`'s class.
    pub fn unmatched_select(
        &mut self,
        (id, qual): (NodeId, TNodeId),
        (syms, prefix): (&[SymbolId], TypeId),
        name: &str,
        (pt, ctx): (Pt, Ctx),
        what: Refusal,
    ) -> TNodeId {
        let Pt::Fun(proto) = pt else { return self.unchosen(id, what, pt) };
        if name == nme::UNAPPLY
            || name == nme::UNAPPLY_SEQ
            || self.unusable_for_inference(pt)
            || !decided(self, proto, syms, false)
        {
            return self.unchosen(id, what, pt);
        }
        if viewable(self, qual, name, proto, ctx) {
            return self.refusing_only(|t| t.unchosen(id, what, pt));
        }
        if name != nme::CONSTRUCTOR && view_searched(self, qual, name, ctx) {
            return self.unchosen(id, what, pt);
        }

        let resolution = Resolution { prefix: Some(prefix), pt, ctx, member: None, tupling: true };
        let listed = resolution.overload_error(self, id, syms, None);
        listed.unwrap_or_else(|| self.error(id, NO_MATCHING_OVERLOAD.message()))
    }
}

/// Checks whether a conversion of `qual` or an extension method may stand for its member `name`
/// called with the arguments of `proto` (dotty's `tryExtensionOrConversion`): `true` unless
/// `qual`'s type has no type variables and a class, no extension method `name` is visible, no
/// implicit in `ctx` or in the implicit scope of the qualifier's, an argument's or the expected
/// result's type may give that class a member `name` that takes the first argument, as
/// `double2bigDecimal` for `1.5f * BigDecimal(2)`; `false` for a constructor.
fn viewable(t: &mut Typer<'_>, qual: TNodeId, name: &str, proto: usize, ctx: Ctx) -> bool {
    let tpe = t.tpd.tpe(qual);
    if name == nme::CONSTRUCTOR {
        return false;
    }
    if !t.is_fully_defined(tpe) || t.extension_visible(name, ctx) {
        return true;
    }
    let widened = t.u.widen(tpe);
    let (Some(q), Some(sites)) = (t.u.class_symbol(widened), view_sites(t, tpe, proto)) else { return true };
    let arg = first_arg(t, proto);
    t.may_view_from(q, &sites, name, arg, ctx, true)
}

/// Checks whether the view search for a member `name` of `qual` finds something or is unsure.
fn view_searched(t: &mut Typer<'_>, qual: TNodeId, name: &str, ctx: Ctx) -> bool {
    let (found, clean, _) = t.speculatively(|t| t.viewed(qual, Goal::Member(name), ctx));
    !clean || !matches!(found, Ok(None))
}

/// Finds the first argument of `proto` if typed and not named, as `true` in `a.f(true, 1)`.
fn first_arg(t: &Typer<'_>, proto: usize) -> Option<CallArg> {
    let p = &t.protos[proto];
    let &first = p.args.first()?;
    if matches!(t.ast.tree(first), Tree::NamedArg { .. }) {
        return None;
    }
    let typed = (*p.typed.as_ref()?.first()?)?;
    Some(CallArg { index: 0, found: t.tpd.tpe(typed) })
}

/// Collects the types whose implicit scope dotty's view search for a call of `proto` on a
/// qualifier of type `qual` covers: the qualifier's, the arguments' and the expected result's
/// (dotty's `ViewProto` of a `SelectionProto` with a `FunProto`); `None` if an argument is left
/// untyped, as a function literal.
fn view_sites(t: &Typer<'_>, qual: TypeId, proto: usize) -> Option<Vec<TypeId>> {
    let p = &t.protos[proto];
    let mut sites = vec![qual];
    for arg in p.typed.as_ref()? {
        sites.push(t.tpd.tpe((*arg)?));
    }
    if let Pt::Type(result) = p.pt {
        sites.push(result);
    }
    Some(sites)
}
