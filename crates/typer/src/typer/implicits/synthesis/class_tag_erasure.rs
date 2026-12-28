// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//   compiler/src/dotty/tools/dotc/core/TypeUtils.scala
//! The class a synthesized `ClassTag[T]` or `Manifest[T]` names: whether `T` erases alike in
//! every instance and the class it erases to.

use super::class_tag_unions::union_class;
use crate::defn::ARRAY;
use crate::typer::Typer;
use tasty::{Erased, Kind, SymbolId, Type, TypeId, Universe};

const EMPTY_TUPLE: &str = "scala.Tuple$package$.EmptyTuple$";
/// The prefix of the full names of the context function classes, which erase to `FunctionN`.
const CONTEXT_FUNCTION: &str = "scala.ContextFunction";

/// Determines whether all values of `tpe` share one runtime class, seeing through opaque types
/// (dotty's `hasStableErasure`); not so for a type parameter or an abstract type member.
pub fn has_stable_erasure(t: &mut Typer<'_>, tpe: TypeId) -> bool {
    let tpe = translucent(t, tpe);
    if let Some((tycon, args)) = t.u.applied(tpe).map(|(tycon, args)| (tycon, args.to_vec()))
        && t.referenced(tycon).is_some_and(|s| t.u.symbol(s).kind != Kind::Class)
    {
        return t.u.expand_upper(tycon, &args).is_some_and(|hi| hi != tpe && has_stable_erasure(t, hi));
    }
    match *t.u.ty(tpe) {
        Type::And(a, b) | Type::Or(a, b, _) => has_stable_erasure(t, a) && has_stable_erasure(t, b),
        Type::Applied(inner, _)
        | Type::Refined(inner, ..)
        | Type::Annotated(inner, _)
        | Type::Flexible(inner) => has_stable_erasure(t, inner),
        Type::Constant(..) | Type::Str(_) => true,
        Type::Sym(..) | Type::TypeRef(..) | Type::TermRef(..) => match t.referenced(tpe) {
            Some(s) if t.u.symbol(s).kind == Kind::Class => true,
            Some(s) if t.u.symbol(s).kind.is_term() => {
                let widened = t.u.widen(tpe);
                widened != tpe && has_stable_erasure(t, widened)
            }
            _ => false,
        },
        _ => false,
    }
}

/// Finds a reference to the class `tpe` erases to, `tpe` seen through opaque types and with
/// generic tuples normalized: an array or a value class itself, else the class among those of the
/// sides of `tpe`, their base classes and `Object` that erases as `tpe` does; for a context
/// function type the `FunctionN` it erases to.
pub fn erased_class_type(t: &mut Typer<'_>, tpe: TypeId) -> Option<TypeId> {
    let tpe = translucent_upper(t, tpe);
    let tpe = t.normalized_tuple_type(tpe);
    if let Some(args) = t.types().class_args(tpe, ARRAY) {
        return Some(erased_array(t, tpe, &args));
    }
    let mut classes = Vec::new();
    side_classes(t, tpe, &mut classes);
    if let [c] = classes[..]
        && t.u.underlying(c).is_some()
    {
        return Some(crate::defn::type_ref(t.u, c));
    }
    let tuple = |u: &mut Universe, c| matches!(u.full_name(c).as_str(), "scala.*:" | EMPTY_TUPLE);
    if classes.is_empty() || classes.iter().any(|&c| tuple(t.u, c)) {
        return None;
    }
    if classes.iter().any(|&c| t.u.underlying(c).is_some())
        && let Some(lub) = union_class(t, tpe)
    {
        let lub = lub.or_else(|| t.resolve_full_name("java.lang.Object", true))?;
        return Some(crate::defn::type_ref(t.u, lub));
    }
    let erased = t.u.erase(tpe);
    let mut bases: Vec<SymbolId> = classes.iter().flat_map(|&c| t.u.linearization(c)).collect();
    bases.extend(t.resolve_full_name("java.lang.Object", true));
    let found = bases.into_iter().find(|&c| {
        let class = crate::defn::type_ref(t.u, c);
        t.u.underlying(c).is_none()
            && match &erased {
                Erased::Class(name) => t.u.binary_name(c) == *name,
                _ => t.u.erase(class) == erased,
            }
    });
    let found = match (found, &erased) {
        (Some(c), _) => c,
        (None, Erased::Class(name))
            if classes.iter().all(|&c| t.u.full_name(c).starts_with(CONTEXT_FUNCTION)) =>
        {
            t.resolve_full_name(name, true)?
        }
        (None, _) => return None,
    };
    Some(crate::defn::type_ref(t.u, found))
}

/// Makes array type `tpe` with type arguments `args` the array of the class its element erases
/// to, a wildcard element by its upper bound: `Array[String]` for `Array[? <: String]` (dotty's
/// `escapeJavaArray` of the erasure); `tpe` itself unless it erases to an array of a class.
fn erased_array(t: &mut Typer<'_>, tpe: TypeId, args: &[TypeId]) -> TypeId {
    let (&[elem], Erased::Array(_)) = (args, t.u.erase(tpe)) else { return tpe };
    let elem = match *t.u.ty(elem) {
        Type::Bounds(_, hi) => hi,
        _ => elem,
    };
    let (Some(elem), Some((tycon, _))) = (erased_class_type(t, elem), t.u.applied(tpe)) else { return tpe };
    t.u.intern_applied(tycon, &[elem])
}

/// Adds the classes of the sides of intersection or union `tpe`, or of `tpe`, to `out`.
fn side_classes(t: &mut Typer<'_>, tpe: TypeId, out: &mut Vec<SymbolId>) {
    let tpe = translucent_upper(t, tpe);
    match *t.u.ty(tpe) {
        Type::And(a, b) | Type::Or(a, b, _) => {
            side_classes(t, a, out);
            side_classes(t, b, out);
        }
        Type::Refined(p, ..) | Type::Annotated(p, _) => side_classes(t, p, out),
        _ => {
            let widened = t.u.widen(tpe);
            let widened = t.u.dealias(widened);
            out.extend(t.u.class_symbol(widened));
        }
    }
}

/// Dealiases `tpe`, reduces its match types and replaces its opaque types by their right-hand
/// sides, as far as they go (dotty's `translucentSuperType`).
pub fn translucent(t: &mut Typer<'_>, tpe: TypeId) -> TypeId {
    let tpe = t.zonk(tpe);
    let mut tpe = t.u.dealias(tpe);
    for _ in 0..16 {
        let next = match *t.u.ty(tpe) {
            Type::Match { .. } => t.u.try_normalize(tpe),
            Type::Alias(a) => Some(a),
            Type::Applied(tycon, _) if t.u.var(tycon).is_some() => var_upper_applied(t, tpe),
            _ => opaque_expansion(t, tpe),
        };
        match next {
            Some(n) if n != tpe => tpe = t.u.dealias(n),
            _ => break,
        }
    }
    tpe
}

/// The upper bound of the uninstantiated type variable `tpe` applies, applied to its arguments,
/// as `Seq[A]` of `?CC[A]` with `CC[X] <: Seq[X]` (dotty's `superType` of an `AppliedType`).
fn var_upper_applied(t: &mut Typer<'_>, tpe: TypeId) -> Option<TypeId> {
    let (tycon, args) = t.u.applied(tpe).map(|(tycon, args)| (tycon, args.to_vec()))?;
    let v = t.u.var(tycon)?;
    let (_, hi) = tasty::TypeVars::bounds(&t.constraint, v);
    let applied = t.u.intern_applied(hi, &args);
    Some(t.u.beta_reduced(applied))
}

/// `translucent` of `tpe`, an applied abstract type or class type parameter replaced by its upper
/// bound applied to the arguments, as `Def[?, Int]` for `d.U[Int]` of `d: Def[?, Int]` and
/// `class Def[O, G] extends Dsl[[X] =>> Def[O, X]]` (dotty's `superType` of an `AppliedType`).
fn translucent_upper(t: &mut Typer<'_>, tpe: TypeId) -> TypeId {
    let mut tpe = translucent(t, tpe);
    while let Some((tycon, args)) = t.u.applied(tpe).map(|(tycon, args)| (tycon, args.to_vec()))
        && t.referenced(tycon).is_some_and(|s| t.u.symbol(s).kind != Kind::Class)
        && let Some(upper) = t.u.expand_upper(tycon, &args).filter(|&upper| upper != tpe)
    {
        tpe = translucent(t, upper);
    }
    tpe
}

/// Finds the class `tpe` refers to, or the one its right-hand side refers to where `tpe` is an
/// opaque type reference.
pub fn class_through_opaque(t: &mut Typer<'_>, tpe: TypeId) -> Option<SymbolId> {
    if let Some(c) = t.types().direct_class(tpe) {
        return Some(c);
    }
    let rhs = opaque_expansion(t, tpe)?;
    t.types().direct_class(rhs)
}

/// The right-hand side of opaque type reference `tpe`, applied to its arguments.
fn opaque_expansion(t: &mut Typer<'_>, tpe: TypeId) -> Option<TypeId> {
    let (tycon, args) = t.u.applied(tpe).map_or((tpe, Vec::new()), |(tycon, args)| (tycon, args.to_vec()));
    let s = t.referenced(tycon)?;
    if t.u.symbol(s).kind != Kind::Type || !t.u.symbol(s).flags.has(tasty::tags::OPAQUE) {
        return None;
    }
    t.complete(s);
    let rhs = t.u.opaque_alias(s).unwrap_or_else(|| t.u.info(s));
    let rhs = match *t.u.ty(rhs) {
        Type::Alias(a) => a,
        Type::Bounds(..) => return None,
        _ => rhs,
    };
    if args.is_empty() {
        return Some(rhs);
    }
    let applied = t.u.intern_applied(rhs, &args);
    Some(t.u.beta_reduced(applied))
}
