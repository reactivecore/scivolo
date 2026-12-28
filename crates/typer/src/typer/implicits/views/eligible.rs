// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Whether an implicit may serve a view search, so that it hides outer ones of its name.

use super::super::super::Typer;
use super::super::alt_types::alt_type;
use super::super::as_good::relaxed_conforms;
use super::super::candidates::Candidate;
use super::member_fits::lacks_member;
use super::view_kinds::{ViewKind, candidate_value, extension_members, view_kind};
use super::{Goal, ViewSearch};
use tasty::{Binding, SymbolId, TypeId};

/// The parameter type of a conversion and its result for the tree converted.
type Conversion = (TypeId, TypeId);

impl ViewSearch<'_> {
    /// Tells whether candidate `c` offers the extension method the goal names for the tree, or
    /// converts by its type the tree to one that may fit the goal, type parameters taken to fit any
    /// type within their bounds and the constraint unchanged (dotty's `candidateKind` for a
    /// `ViewProto`): with `implicit def m(s: String): M` in scope, an outer
    /// `implicit def m(i: Int): M` still converts `1`.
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
            conversion_type(t, info, m, from).is_none_or(|(receiver, _)| may_take(t, from, receiver))
        })
    }

    fn may_convert(&self, t: &mut Typer<'_>, c: Candidate) -> bool {
        let from = self.source(t);
        let tpe = alt_type(t, c);
        let Some((param, result)) = conversion_type(t, tpe, c.sym, from) else { return true };
        if !may_take(t, from, param) {
            return false;
        }

        let Goal::Conform(pt) = self.goal else { return !lacks_member(t, result, self.goal) };
        let value = t.wildcard_result(result, Some(c.sym));
        let (value, pt) = (t.types().vars_assumed(value), t.types().wild_approx(pt));
        relaxed_conforms(&mut t.types(), value, pt)
    }

    /// Determines the widened type of the tree converted.
    fn source(&self, t: &mut Typer<'_>) -> TypeId {
        let from = t.zonk(t.tpd.tpe(self.tree));
        t.u.widen(from)
    }
}

/// Tells whether a parameter of type `param`, its type variables taken to fit any type within their
/// bounds, may take a value of type `from`.
fn may_take(t: &mut Typer<'_>, from: TypeId, param: TypeId) -> bool {
    let from = t.types().wild_approx(from);
    let (bounded, assumed) = (t.types().wild_approx(param), t.types().vars_assumed(param));
    [bounded, assumed].into_iter().all(|p| relaxed_conforms(&mut t.types(), from, p))
}

/// Determines the parameter type of conversion or extension method `sym` of type `tpe`, its type
/// parameters made type variables, and its result for an argument of type `from`; `None` for one
/// that is neither a method of one parameter nor a function.
fn conversion_type(t: &mut Typer<'_>, tpe: TypeId, sym: SymbolId, from: TypeId) -> Option<Conversion> {
    let tpe = t.poly_instance(tpe, sym, false);
    let value = t.strip_implicit_clauses(tpe, sym).0;
    if let Some(Binding { binder, params, result, .. }) = t.u.method(value) {
        let [(name, param)] = params[..] else { return None };
        let result = t.applied_result(result, (binder, &[name]), Some(sym), &[from]);
        let param = t.u.by_name(param).unwrap_or(param);
        return Some((t.u.widen(param), result));
    }

    let function = t.function_class(1).and_then(|f| t.u.class_symbol(f))?;
    let value = t.u.widen(value);
    let base = t.u.base_type(value, function)?;
    let (_, &[param, result]) = t.u.applied(base)? else { return None };
    Some((t.u.widen(param), result))
}
