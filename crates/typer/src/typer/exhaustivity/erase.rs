// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The types of patterns without the types they bind (dotty's `erase`).

use crate::tpd::TNodeId;
use crate::typer::Typer;
use tasty::{ANY, Type, TypeId};

/// The type of wildcard pattern `pat`, the type of the value it matches (dotty's `project` of an
/// `Ident`).
pub fn wildcard_type(t: &mut Typer<'_>, pat: TNodeId) -> TypeId {
    let tpe = t.tpd.tpe(pat);
    let tpe = t.stripped(tpe);
    erased_value_type(t, tpe)
}

/// Type `tp` of a value with a type the pattern binds as its upper bound, as an argument as a
/// wildcard, `F[?]` for `F[A$1]` (dotty's `erase` with `isValue`).
fn erased_value_type(t: &mut Typer<'_>, tp: TypeId) -> TypeId {
    let ty = *t.u.ty(tp);
    match ty {
        Type::Applied(tycon, _) if t.is_pattern_bound_ref(tycon) => ANY,
        Type::Or(a, b, soft) => {
            let (a, b) = (erased_value_type(t, a), erased_value_type(t, b));
            t.u.intern_type(Type::Or(a, b, soft))
        }
        Type::And(a, b) => {
            let (a, b) = (erased_value_type(t, a), erased_value_type(t, b));
            t.u.intern_type(Type::And(a, b))
        }
        Type::Refined(parent, ..) => erased_value_type(t, parent),
        _ if t.is_pattern_bound_ref(tp) => {
            let info = t.u.sym_ref(tp).map(|(_, s)| t.u.info(s));
            match info.and_then(|i| t.u.bounds(i)) {
                Some((_, hi)) => erased_value_type(t, hi),
                None => ANY,
            }
        }
        _ => erased_extractor_type(t, tp, false),
    }
}

/// Extractor pattern type `tp` with the types the pattern binds as wildcards, inside an array
/// (`in_array`) as their bounds, and refinements as their parents (dotty's `erase` of a `Prod`'s
/// type), as `Some[Boolean]` of `case Some(true)` but `C[?]` of `case C(v)` binding `C[T$1]`.
pub fn erased_extractor_type(t: &mut Typer<'_>, tp: TypeId, in_array: bool) -> TypeId {
    let wildcard = |t: &mut Typer<'_>| t.u.intern_type(Type::Wildcard(None));
    let ty = *t.u.ty(tp);
    match ty {
        Type::Applied(tycon, _) if t.is_pattern_bound_ref(tycon) => wildcard(t),
        Type::Applied(tycon, args) => {
            let inner = t.is_array_or_opaque_array(tycon);
            let args = t.u.types_of(args).to_vec();
            let args: Vec<TypeId> = args.into_iter().map(|a| erased_extractor_type(t, a, inner)).collect();
            let args = t.u.intern_types(&args);
            t.u.intern_type(Type::Applied(tycon, args))
        }
        Type::Or(a, b, soft) => {
            let (a, b) = (erased_extractor_type(t, a, in_array), erased_extractor_type(t, b, in_array));
            t.u.intern_type(Type::Or(a, b, soft))
        }
        Type::And(a, b) => {
            let (a, b) = (erased_extractor_type(t, a, in_array), erased_extractor_type(t, b, in_array));
            t.u.intern_type(Type::And(a, b))
        }
        Type::Refined(parent, ..) => erased_extractor_type(t, parent, in_array),
        _ if t.is_pattern_bound_ref(tp) => match t.u.sym_ref(tp) {
            Some((_, s)) if in_array => t.u.info(s),
            _ => wildcard(t),
        },
        _ => tp,
    }
}
