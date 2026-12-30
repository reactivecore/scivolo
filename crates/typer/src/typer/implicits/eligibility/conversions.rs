// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Whether an implicit may convert a tree or offer an extension method for it (dotty's
//! `viewCandidateKind`).

use super::super::super::Typer;
use super::super::as_good::may_conform;
use super::super::candidates::Candidate;
use super::super::views::Goal;
use super::super::views::called_members::{offered_members, selectable_after_view};
use super::super::views::member_fits::lacks_member;
use super::super::views::view_kinds::{ViewKind, candidate_value, extension_members, view_kind};
use super::param_classes::takes_other_class;
use super::reference_type;
use super::result_classes::gives_other_member;
use crate::ctx::Ctx;
use tasty::{ANY, Binding, SymbolId, Type, TypeId};

/// A conversion, or extension method, as its receiver is tried on it.
struct Conversion {
    param: TypeId,
    /// The result, the parameter in it approximated by a wildcard of its type.
    result: TypeId,
    /// Whether its type parameters are taken to fit only types within their bounds.
    bounded: bool,
}

/// Tells whether candidate `c` converts by its type a tree of type `from` to one that may fit
/// `goal`, searched in `ctx`: with `implicit def m(s: String): M` in scope, an outer
/// `implicit def m(i: Int): M` still converts `1`.
///
/// Type parameters fit any type, within their bounds only where the converted parameter follows
/// them directly: `implicit def m[A <: AnyVal](a: A): M` is no candidate for a `String`,
/// `given m: [A <: AnyVal] => Conversion[A, M]` is one, which hides an outer `m`.
pub fn converts(t: &mut Typer<'_>, c: Candidate, from: TypeId, (goal, ctx): (Goal, Ctx)) -> bool {
    !takes_other_class(t, c, from)
        && !goal.member().is_some_and(|name| gives_other_member(t, c.sym, name))
        && view_kind(t, c) != ViewKind::None
        && t.unconstrained(|t| may_convert(t, c, from, (goal, ctx)))
}

/// Tells whether an extension method `name` of the value candidate `c` gives may take a tree of
/// type `from` as its receiver (dotty's `hasExtensionMethodNamed`), or whether that is unknown as
/// the value has another member of that name.
pub fn extends(t: &mut Typer<'_>, c: Candidate, from: TypeId, name: &str) -> bool {
    let Ok(value) = candidate_value(t, c) else { return false };
    let Ok(methods) = extension_members(t, value, name) else { return true };
    !methods.is_empty()
        && t.unconstrained(|t| {
            let tpe = reference_type(t, c);
            let tpe = t.poly_instance(tpe, c.sym, false);
            let container = t.strip_implicit_clauses(tpe, c.sym).0;
            let from = source(t, from);
            methods.into_iter().any(|m| {
                let method = t.ref_type(Some(container), m);
                let info = t.method_info(method).unwrap_or(method);
                Conversion::of(t, info, m)
                    .is_none_or(|extension| Conversion { bounded: false, ..extension }.may_take(t, from))
            })
        })
}

fn may_convert(t: &mut Typer<'_>, c: Candidate, from: TypeId, (goal, ctx): (Goal, Ctx)) -> bool {
    let from = source(t, from);
    let tpe = reference_type(t, c);
    let Some(conversion) = Conversion::of(t, tpe, c.sym) else { return true };
    if !conversion.may_take(t, from) {
        return false;
    }

    let value = t.wildcard_result(conversion.result, Some(c.sym));
    let value = t.context_result(value);
    let Goal::Conform(pt) = goal else { return may_select(t, value, (goal, ctx)) };
    let value = captured(t, value);
    let pt = t.types().wild_approx(pt);
    may_conform(&mut t.types(), value, pt)
}

/// Tells whether a conversion's result `value` may have the member `goal` names, not one that is
/// private or otherwise inaccessible in `ctx`.
fn may_select(t: &mut Typer<'_>, value: TypeId, (goal, ctx): (Goal, Ctx)) -> bool {
    if lacks_member(t, value, goal) {
        return false;
    }
    let members = goal.member().map(|name| offered_members(t, value, name)).unwrap_or_default();
    members.is_empty() || members.into_iter().any(|m| selectable_after_view(t, m, value, ctx))
}

/// Determines the widened type of a tree of type `from` to convert, its wildcards captured.
fn source(t: &mut Typer<'_>, from: TypeId) -> TypeId {
    let from = t.zonk(from);
    let widened = t.u.widen(from);
    captured(t, widened)
}

impl Conversion {
    /// Reads conversion or extension method `sym` of type `tpe`, its type parameters made type
    /// variables, a singleton parameter type widened unless it follows an implicit clause, as in
    /// `given c: (d: D) => Conversion[3, M]`, which converts no `3` (dotty's `adjustSingletonArg`);
    /// `None` if it is neither a method of one parameter nor a function.
    fn of(t: &mut Typer<'_>, tpe: TypeId, sym: SymbolId) -> Option<Conversion> {
        let tpe = t.poly_instance(tpe, sym, false);
        let (value, clauses) = t.strip_implicit_clauses(tpe, sym);
        if let Some(Binding { binder, params, .. }) = t.u.method(value) {
            let &[(_, param)] = params else { return None };
            let Type::Method { params, result, .. } = *t.u.ty(value) else { return None };
            let given = Type::Method { binder, params, result, implicit: true, contextual: true };
            let given = t.u.intern_type(given);
            let result = t.wildcard_result(given, Some(sym));
            let direct = clauses == 0;
            let param = if direct { widened_param(t, param) } else { param };
            return Some(Conversion { param, result, bounded: direct });
        }

        let function = t.function_class(1).and_then(|f| t.u.class_symbol(f))?;
        let value = t.u.widen(value);
        let base = t.u.base_type(value, function)?;
        let (_, &[param, result]) = t.u.applied(base)? else { return None };
        let param = if clauses == 0 { t.u.widen(param) } else { param };
        Some(Conversion { param, result, bounded: false })
    }

    /// Tells whether the parameter may take a value of type `from`.
    fn may_take(&self, t: &mut Typer<'_>, from: TypeId) -> bool {
        let from = t.types().wild_approx(from);
        if !may_conform(&mut t.types(), from, self.param) {
            return false;
        }
        let bounded = t.types().wild_approx(self.param);
        !self.bounded || may_conform(&mut t.types(), from, bounded)
    }
}

/// Widens parameter type `param` of a conversion method, one deriving from `Singleton` to `Any`
/// (dotty's `ImplicitRefs.widenSingleton`): `A <: Singleton & Int` makes it a candidate for a
/// `String`.
fn widened_param(t: &mut Typer<'_>, param: TypeId) -> TypeId {
    let widened = t.u.widen(param);
    let approximated = t.types().wild_approx(widened);
    let upper = match *t.u.ty(approximated) {
        Type::Wildcard(bounds) => bounds.and_then(|b| t.u.bounds(b)).map_or(ANY, |(_, hi)| hi),
        _ => approximated,
    };
    let singleton = t.u.defn().singleton;
    if t.u.base_type(upper, singleton).is_some() { ANY } else { widened }
}

/// Captures the wildcards of `tpe` and of its type arguments: `Box[?]` may fit the parameter of
/// `implicit def m[A](b: Box[A]): M`, also inside a list (dotty's `compareCaptured` under
/// `Mode.TypevarsMissContext`).
fn captured(t: &mut Typer<'_>, tpe: TypeId) -> TypeId {
    let tpe = t.captured_wildcards(tpe).unwrap_or(tpe);
    let Some((tycon, args)) = t.u.applied(tpe).map(|(tycon, args)| (tycon, args.to_vec())) else {
        return tpe;
    };
    let captured_args: Vec<TypeId> = args.iter().map(|&a| captured(t, a)).collect();
    if captured_args == args { tpe } else { t.u.intern_applied(tycon, &captured_args) }
}
