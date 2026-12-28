// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Whether an implicit may serve a view search, so that it hides outer ones of its name.

use super::super::super::Typer;
use super::super::alt_types::alt_type;
use super::super::as_good::relaxed_conforms;
use super::super::candidates::Candidate;
use super::conversions::selectable_after_view;
use super::member_fits::lacks_member;
use super::view_kinds::{ViewKind, candidate_value, extension_members, view_kind};
use super::{Goal, ViewSearch};
use tasty::{ANY, Binding, SymbolId, Type, TypeId};

/// A conversion, or extension method, as its receiver is tried on it.
struct Conversion {
    param: TypeId,
    /// The result, the parameter in it approximated by a wildcard of its type.
    result: TypeId,
    /// Whether its type parameters are taken to fit only types within their bounds.
    bounded: bool,
}

impl ViewSearch<'_> {
    /// Tells whether candidate `c` offers the extension method the goal names for the tree, or
    /// converts by its type the tree to one that may fit the goal, the constraint unchanged (dotty's
    /// `candidateKind` for a `ViewProto`): with `implicit def m(s: String): M` in scope, an outer
    /// `implicit def m(i: Int): M` still converts `1`.
    ///
    /// Type parameters fit any type, within their bounds only where the converted parameter follows
    /// them directly: `implicit def m[A <: AnyVal](a: A): M` is no candidate for a `String`,
    /// `given m: [A <: AnyVal] => Conversion[A, M]` is one, which hides an outer `m`.
    pub fn is_eligible(&self, t: &mut Typer<'_>, c: Candidate) -> bool {
        if self.goal.member().is_some_and(|name| t.unconstrained(|t| self.may_extend(t, c, name))) {
            return true;
        }
        view_kind(t, c) != ViewKind::None && t.unconstrained(|t| self.may_convert(t, c))
    }

    /// Tells whether an extension method `name` of the value candidate `c` gives may take the tree
    /// as its receiver (dotty's `hasExtensionMethodNamed`).
    fn may_extend(&self, t: &mut Typer<'_>, c: Candidate, name: &str) -> bool {
        let Ok(value) = candidate_value(t, c) else { return false };
        let methods = extension_members(t, value, name).unwrap_or_default();
        let from = self.source(t);
        methods.into_iter().any(|m| {
            let method = t.ref_type(Some(value), m);
            let info = t.method_info(method).unwrap_or(method);
            Conversion::of(t, info, m)
                .is_none_or(|extension| Conversion { bounded: false, ..extension }.may_take(t, from))
        })
    }

    fn may_convert(&self, t: &mut Typer<'_>, c: Candidate) -> bool {
        let from = self.source(t);
        let tpe = alt_type(t, c);
        let Some(conversion) = Conversion::of(t, tpe, c.sym) else { return true };
        if !conversion.may_take(t, from) {
            return false;
        }

        let value = t.wildcard_result(conversion.result, Some(c.sym));
        let value = after_context_functions(t, value);
        let Goal::Conform(pt) = self.goal else { return self.may_select(t, value) };
        let value = captured(t, value);
        let (value, pt) = (t.types().vars_assumed(value), t.types().wild_approx(pt));
        relaxed_conforms(&mut t.types(), value, pt)
    }

    /// Tells whether a conversion's result `value` may have the member the goal names, not one
    /// that is private or otherwise inaccessible.
    fn may_select(&self, t: &mut Typer<'_>, value: TypeId) -> bool {
        if lacks_member(t, value, self.goal) {
            return false;
        }
        let members = self.goal.member().map(|name| t.type_members(value, name)).unwrap_or_default();
        members.is_empty() || members.into_iter().any(|m| selectable_after_view(t, m, value, self.ctx))
    }

    /// Determines the widened type of the tree converted, its wildcards captured.
    fn source(&self, t: &mut Typer<'_>) -> TypeId {
        let from = t.zonk(t.tpd.tpe(self.tree));
        let widened = t.u.widen(from);
        captured(t, widened)
    }
}

impl Conversion {
    /// Reads conversion or extension method `sym` of type `tpe`, its type parameters made type
    /// variables; `None` if it is neither a method of one parameter nor a function.
    fn of(t: &mut Typer<'_>, tpe: TypeId, sym: SymbolId) -> Option<Conversion> {
        let tpe = t.poly_instance(tpe, sym, false);
        let (value, clauses) = t.strip_implicit_clauses(tpe, sym);
        if let Some(Binding { binder, params, .. }) = t.u.method(value) {
            let &[(_, param)] = params else { return None };
            let Type::Method { params, result, .. } = *t.u.ty(value) else { return None };
            let given = Type::Method { binder, params, result, implicit: true, contextual: true };
            let given = t.u.intern_type(given);
            let result = t.wildcard_result(given, Some(sym));
            return Some(Conversion { param: widened_param(t, param), result, bounded: clauses == 0 });
        }

        let function = t.function_class(1).and_then(|f| t.u.class_symbol(f))?;
        let value = t.u.widen(value);
        let base = t.u.base_type(value, function)?;
        let (_, &[param, result]) = t.u.applied(base)? else { return None };
        Some(Conversion { param: t.u.widen(param), result, bounded: false })
    }

    /// Tells whether the parameter may take a value of type `from`.
    fn may_take(&self, t: &mut Typer<'_>, from: TypeId) -> bool {
        let from = t.types().wild_approx(from);
        let assumed = t.types().vars_assumed(self.param);
        if !relaxed_conforms(&mut t.types(), from, assumed) {
            return false;
        }
        let bounded = t.types().wild_approx(self.param);
        !self.bounded || relaxed_conforms(&mut t.types(), from, bounded)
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

/// Determines the result of `value` after the context functions it gives, as `M` for
/// `DummyImplicit ?=> M` (dotty's `normalize`).
fn after_context_functions(t: &mut Typer<'_>, mut value: TypeId) -> TypeId {
    while let Some((_, result)) = t.context_function_parts(value) {
        value = result;
    }
    value
}
