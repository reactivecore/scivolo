// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! `NotGiven[T]` (dotty's `isNotGiven` with `negateIfNot`): `NotGiven.value` where the search for
//! `T` finds nothing.

use super::super::type_ops::TypeOps;
use super::super::{Pt, Refusal, Typer};
use super::misfits::NOT_FOUND;
use super::search::{AMBIGUOUS, ImplicitSearch};
use super::synthesis::special_classes;
use crate::ctx::Ctx;
use crate::defn::MIRROR;
use crate::tpd::TNodeId;
use syntax::ast::Span;
use tasty::{Kind, Type, TypeId, TypeVars};

/// The refusal of `NotGiven` where the library lacks its object.
const NO_NOT_GIVEN: Refusal = Refusal::gap("NotGiven");

/// `T` if `pt` is `NotGiven[T]`, also through aliases.
pub fn not_given_arg(ty: &mut TypeOps<'_>, pt: TypeId) -> Option<TypeId> {
    let pt = ty.u.dealias(pt);
    match ty.class_args(pt, "scala.util.NotGiven")?[..] {
        [arg] => Some(arg),
        _ => None,
    }
}

/// The classes of types this search does not find as dotty does: context functions always,
/// mirrors where the search synthesizes them.
const UNSEARCHED: [&str; 2] = ["scala.ContextFunction", MIRROR];

/// Whether `negated`, or a bound of type variable `negated`, is of an `UNSEARCHED` class, refined
/// or intersected, as `Mirror { type MirroredType = T }`, to which `Mirror.Of[T]` dealiases; a
/// `Mirror` counts only if `synthesizes`.
fn is_unsearched(t: &mut Typer<'_>, negated: TypeId, synthesizes: bool) -> bool {
    let types = match t.u.var(negated) {
        Some(v) => <[TypeId; 2]>::from(t.constraint.bounds(v)).to_vec(),
        None => vec![negated],
    };
    let unsearched = if synthesizes { &UNSEARCHED[..] } else { &UNSEARCHED[..1] };
    types.into_iter().any(|tpe| has_unsearched_part(t, tpe, unsearched))
}

/// Whether `tpe`, the parent of its refinements or a part of the intersection it is, is of a
/// class of `unsearched`.
fn has_unsearched_part(t: &mut Typer<'_>, tpe: TypeId, unsearched: &[&str]) -> bool {
    let tpe = t.u.dealias(tpe);
    match *t.u.ty(tpe) {
        Type::Refined(parent, ..) | Type::Rec(_, parent) | Type::Annotated(parent, _) => {
            has_unsearched_part(t, parent, unsearched)
        }
        Type::And(a, b) => has_unsearched_part(t, a, unsearched) || has_unsearched_part(t, b, unsearched),
        _ => t.u.class_symbol(tpe).is_some_and(|class| {
            let name = t.u.full_name(class);
            unsearched.iter().any(|u| name.starts_with(u))
        }),
    }
}

/// Whether the search for the `T` of `NotGiven[T]` synthesizes an argument: dotty searches the
/// argument of `NotGiven.amb1[U](using U)` with `U <: T` and synthesizes one for the base type of
/// `U` of a special class, which lacks the refinements of `T`, only where it conforms to `T`
/// (`Synthesizer.tryAll`). So a `ClassTag[Int]` and a `ClassTag[Int] & Serializable` are
/// synthesized, a `Mirror.Of[P]` is not; a type variable `T` counts as synthesized.
fn synthesizes(t: &mut Typer<'_>, negated: TypeId) -> bool {
    if t.u.var(negated).is_some() {
        return true;
    }
    special_classes(t.u, negated).into_iter().any(|special| {
        let base = t.u.base_type(negated, special.class);
        base.is_some_and(|base| t.types().frozen_conforms(base, negated))
    })
}

/// Whether an implicit argument of type `negated`, the `T` of a `NotGiven[T]`, exists at `at` in
/// `ctx`, searched `depth` deep as dotty's `NotGiven.amb1` searches it; the constraint unchanged.
/// An argument with type variables of its own must still conform once they are instantiated, as
/// they are in the type `NotGiven[U]` of `amb1[U](using U)`: `given [A >: L <: U]: Contra[A]` is
/// no `Contra[L]` of a contravariant `Contra` for unrelated `L` and `U`, as `A` becomes `U`.
pub fn negation_exists(
    t: &mut Typer<'_>,
    negated: TypeId,
    at: Span,
    ctx: Ctx,
    depth: u32,
) -> Result<bool, Refusal> {
    finds_negated(t, ImplicitSearch::new(negated, at, ctx, depth, Vec::new()))
}

/// Tells whether `search`, of the `T` of a `NotGiven[T]`, finds an argument; the constraint
/// unchanged.
fn finds_negated(t: &mut Typer<'_>, mut search: ImplicitSearch) -> Result<bool, Refusal> {
    let negated = search.pt;
    search.synthesizes = synthesizes(t, negated);
    t.trial_succeeds(|t| {
        let from = t.constraint.count();
        let found = search.run(t)?;
        if t.constraint.pending_from(from).next().is_none() {
            return Ok(found);
        }

        t.interpolate(found, Pt::Type(negated), from)?;
        let tpe = t.zonk(t.tpd.tpe(found));
        if t.conforms(tpe, negated) { Ok(found) } else { Err(NOT_FOUND) }
    })
}

impl ImplicitSearch {
    /// Gives `NotGiven.value` if no implicit argument of type `negated` exists or its search is
    /// ambiguous, as dotty's `negateIfNot` negates each failure. Type variables in `negated` are
    /// searched under the constraint as dotty does: `NotGiven.value` if no argument fits any of
    /// their instances. A refined `Mirror`, as `Mirror.Of[P]`, is not synthesized (`synthesizes`),
    /// so its `NotGiven` is given unless an implicit of it is in scope. Refused: the `NotGiven` of a
    /// context function type or of a `Mirror` the search synthesizes. In a by-name `NotGiven[T]` the
    /// implicits under construction are arguments for `T` too, so `given c: [B] => (=> NotGiven[B]) => C`
    /// never applies.
    pub fn not_given(&self, t: &mut Typer<'_>, negated: TypeId) -> Result<TNodeId, Refusal> {
        let synthesized = synthesizes(t, negated);
        if is_unsearched(t, negated, synthesized) {
            return Err(Refusal::gap("NotGiven of a context function or Mirror"));
        }
        let mut search = ImplicitSearch::new(negated, self.at, self.ctx, self.depth + 1, Vec::new());
        search.by_name = self.by_name;
        let before = t.history.tries;
        let found = finds_negated(t, search);
        t.count_negation(before, self.at);
        match found {
            Ok(true) => return Err(NOT_FOUND),
            Ok(false) => {}
            Err(AMBIGUOUS) => {}
            Err(r) => return Err(r),
        }
        let module = t.resolve_full_name("scala.util.NotGiven", false).ok_or(NO_NOT_GIVEN)?;
        let module_class = t.u.module_class(module).ok_or(NO_NOT_GIVEN)?;
        let value = t.u.decls_named(module_class, names::nme::VALUE);
        let value = value.into_iter().find(|&d| t.u.symbol(d).kind == Kind::Def);
        let value = value.ok_or(Refusal::gap("NotGiven.value"))?;
        let class = crate::defn::type_ref(t.u, module_class);
        let this = t.u.intern_type(Type::This(class));
        let tpe = t.u.intern_type(Type::Sym(Some(this), value));
        Ok(t.build().ident(value, tpe, self.at))
    }
}
