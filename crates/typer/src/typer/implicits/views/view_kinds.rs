// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Which implicits convert a tree (dotty's `candidateKind` for a view prototype): a method of one
//! explicit parameter, or a value, or a method's result after its implicit clauses, of a class
//! deriving from `Conversion` or `<:<`; and which offer an extension method.

use super::super::super::type_ops::TypeOps;
use super::super::super::{Refusal, Typer};
use super::super::candidates::Candidate;
use super::Goal;
use crate::ctx::Ctx;
use names::nme;
use tasty::{Binding, Kind, SymbolId, Type, TypeId};

/// The classes whose values convert a tree of their first type argument to their second.
pub const VIEW_CLASSES: [&str; 2] = ["scala.Conversion", "scala.<:<"];

/// How an implicit converts a tree.
#[derive(Clone, Copy, PartialEq)]
pub enum ViewKind {
    /// A method applied to the tree after its leading implicit clauses, as `implicit def toBig(i:
    /// Int): BigInt` or `implicit class Ops(using Foo)(x: Any)`.
    Method,
    /// A value whose `apply` is applied to the tree, as `given Conversion[Int, BigInt]`.
    Value,
    /// Not a conversion.
    None,
}

/// Determines how candidate `c` converts a tree.
pub fn view_kind(t: &mut Typer<'_>, c: Candidate) -> ViewKind {
    let value = candidate_value(t, c);
    if !t.u.symbol(c.sym).is_implicit() {
        return ViewKind::None;
    }
    match value {
        Err(1) => ViewKind::Method,
        Ok(value) if is_view_type(t, value) => ViewKind::Value,
        _ => ViewKind::None,
    }
}

/// Tells whether candidate `c` gives a value with an extension method `name`, as
/// `given ops: Ops` whose class defines `extension (s: String) def twice`.
pub fn offers_extension(t: &mut Typer<'_>, c: Candidate, name: &str, ctx: Ctx) -> Result<bool, Refusal> {
    let Ok(value) = candidate_value(t, c) else { return Ok(false) };
    let methods = extension_members(t, value, name)?;
    Ok(methods.into_iter().any(|m| t.is_accessible_from(m, Some(value), ctx)))
}

/// Finds the extension methods `name` of a value of type `value`; fails when the value has
/// another member of that name that is not a method.
pub fn extension_members(t: &mut Typer<'_>, value: TypeId, name: &str) -> Result<Vec<SymbolId>, Refusal> {
    let value = t.u.widen(value);
    let members = match t.u.class_symbol(value) {
        Some(k) => t.class_members(k, name),
        None => t.type_members(value, name),
    };
    let extensions: Vec<SymbolId> =
        members.iter().copied().filter(|&e| t.u.symbol(e).is_extension()).collect();
    if !extensions.is_empty() && members.iter().any(|&m| t.u.symbol(m).kind != Kind::Def) {
        return Err(Refusal::gap("extension method of an implicit value among other members"));
    }
    Ok(extensions)
}

/// Tells whether a value of type `v` derives from `Conversion` or `<:<`.
pub fn is_view_type(t: &mut Typer<'_>, v: TypeId) -> bool {
    let v = t.u.widen(v);
    VIEW_CLASSES
        .iter()
        .any(|name| t.resolve_full_name(name, true).is_some_and(|b| t.u.base_type(v, b).is_some()))
}

/// Strips the aliases, refinements and annotations of the widened type `v` of an implicit value,
/// as `Cfg` of `Cfg.Aux[O]` with `type Aux[O] = Cfg { type Opts = O }`; an opaque type stays.
pub fn value_core(t: &mut Typer<'_>, v: TypeId) -> TypeId {
    let v = t.u.widen(v);
    let mut v = t.u.dealias(v);
    while let Type::Refined(r, ..) | Type::Rec(_, r) | Type::Annotated(r, _) = *t.u.ty(v) {
        v = t.u.dealias(r);
    }
    v
}

/// Tells whether a value of type `value` may convert class `q` to fit `goal` or offers an extension
/// method of its name; one of an intersection, as `Order[Int] & Hash[Int]`, if one of a side may.
pub fn value_may_view(t: &mut Typer<'_>, value: TypeId, q: SymbolId, goal: Goal) -> bool {
    let value = value_core(t, value);
    if let Type::And(a, b) = *t.u.ty(value) {
        return value_may_view(t, a, q, goal) || value_may_view(t, b, q, goal);
    }
    let Some(c) = t.u.class_symbol(value) else { return !opaque_no_view(t, value) };
    if let Some(name) = goal.member()
        && t.class_members(c, name).iter().any(|&e| t.u.symbol(e).is_extension())
    {
        return true;
    }
    let identity = t.u.applied(value).is_some_and(|(_, args)| args.len() == 2 && args[0] == args[1]);
    is_view_type(t, value)
        && !(identity && ["scala.<:<", "scala.=:="].contains(&&*t.u.full_name(c)))
        && apply_may_view(t, value, q, goal)
}

impl TypeOps<'_> {
    /// Tells whether method type `info`, its type parameters stripped, may convert class `q` to fit
    /// `goal` by its one explicit parameter; `None` if `info` has no explicit parameter clause.
    pub fn method_may_view(&mut self, info: TypeId, q: SymbolId, goal: Goal) -> Option<bool> {
        let Binding { params, result, implicit: false, .. } = self.u.method(info)? else { return None };
        let [(_, param)] = *params else { return Some(false) };
        if !self.may_accept(param, q, matches!(goal, Goal::Conform(_))) {
            return Some(false);
        }
        let result = self.strip_implicit(result);
        let result = self.context_result(result);
        Some(match goal {
            Goal::Conform(to) => self.may_conform(result, param, to),
            _ => goal.member().is_none_or(|name| self.may_have(result, param, name)),
        })
    }
}

/// Tells whether a value of type `value`, as `value_core` gives it, has an `apply` member that may
/// convert class `q` to fit `goal`, as `Conversion[String, B]` does not for an `Int`.
fn apply_may_view(t: &mut Typer<'_>, value: TypeId, q: SymbolId, goal: Goal) -> bool {
    let Some(c) = t.u.class_symbol(value) else { return true };
    t.class_members(c, nme::APPLY).into_iter().any(|a| {
        let info = t.u.member_info(value, a);
        let info = t.u.strip_poly(info);
        t.types().method_may_view(info, q, goal) == Some(true)
    })
}

/// Tells whether `v` is an opaque type from TASTy whose upper bound and right-hand side are both
/// class types deriving from neither `Conversion` nor `<:<`, so that a value of type `v` converts
/// nothing inside or outside the opaque's scope.
fn opaque_no_view(t: &mut Typer<'_>, v: TypeId) -> bool {
    let s = match *t.u.ty(v) {
        Type::Sym(_, s) => Some(s),
        Type::TypeRef(..) => t.u.referenced(v),
        _ => None,
    };
    let (Some(s), Some(hi)) = (s, t.u.opaque_upper(v)) else { return false };
    let Some(rhs) = t.u.opaque_rhs(s) else { return false };
    [hi, rhs].into_iter().all(|x| t.u.class_symbol(x).is_some() && !is_view_type(t, x))
}

/// The type of the value candidate `c` gives after its type and implicit parameters, or the
/// number of parameters of its first explicit clause, also one after leading implicit clauses.
pub fn candidate_value(t: &mut Typer<'_>, c: Candidate) -> Result<TypeId, usize> {
    t.complete(c.sym);
    let tpe = t.ref_type(c.prefix, c.sym);
    let mut info = t.method_info(tpe).unwrap_or(tpe);
    info = t.u.strip_poly(info);
    if let Some(m) = t.u.method(info).filter(|m| !m.implicit) {
        return Err(m.params.len());
    }
    let value = t.strip_implicit(info);
    match *t.u.ty(value) {
        Type::ByName(r) => Ok(r),
        Type::Method { .. } => Err(t.u.method(value).map_or(0, |m| m.params.len())),
        Type::Poly { .. } => Err(0),
        _ => Ok(value),
    }
}
