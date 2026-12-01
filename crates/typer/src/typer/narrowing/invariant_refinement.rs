// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/PatternTypeConstrainer.scala
//! The selector type whose arguments a typed pattern constrains (dotty's
//! `assumeInvariantRefinement` in `constrainSimplePatternType`).

use super::super::Typer;
use super::super::dependent_results::has_wildcard;
use tasty::{Type, TypeId};

/// Gives selector type `sel` if pattern type `pat` against it constrains every type argument of
/// their common base class, else `sel` with its variant arguments replaced by `?`; `None` if
/// neither applies.
pub fn constrained_selector(t: &mut Typer, pat: TypeId, sel: TypeId) -> Option<TypeId> {
    match refines_invariantly(t, pat, sel) {
        true => Some(sel),
        false => without_variant_args(t, sel),
    }
}

/// Tells whether pattern type `pat` against `sel` constrains every type argument of their
/// common base class: `pat`'s class final or a case class, or that base class's parameters
/// invariant (dotty's `assumeInvariantRefinement`, the variant arguments otherwise left
/// unconstrained); a wildcard argument of `sel` only where it bounds a pattern-bound type from
/// above; never for an opaque type seen from outside.
fn refines_invariantly(t: &mut Typer, pat: TypeId, sel: TypeId) -> bool {
    let sel = t.dealiased(sel);
    if let Type::Or(a, b, _) = *t.u.ty(sel) {
        return match (t.types().is_null_type(a), t.types().is_null_type(b)) {
            (true, _) => refines_invariantly(t, pat, b),
            (_, true) => refines_invariantly(t, pat, a),
            _ => refines_invariantly(t, pat, a) && refines_invariantly(t, pat, b),
        };
    }
    let widened = t.u.widen(sel);
    if t.is_opaque_ref(pat) || t.is_opaque_ref(widened) {
        return false;
    }
    if has_wildcard(t.u, widened) && !t.wildcards_bound_pattern_types(pat, widened) {
        return false;
    }
    let (Some(p), Some(s)) = (t.u.class_symbol(pat), t.u.class_symbol(widened)) else { return false };
    let flags = t.u.symbol(p).flags;
    if flags.has(tasty::tags::FINAL) || flags.has(tasty::tags::CASE) {
        return true;
    }
    let base = if t.u.derives_from(p, s) { s } else { p };
    t.u.variances(base).iter().all(|&v| v == 0)
}

/// Replaces the arguments at variant parameters of class or opaque type application `sel` by
/// `?` and drops its `Null` parts, as `Map[K, V]` becomes `Map[K, ?]`, since
/// `constrainSimplePatternType` leaves those arguments unconstrained; `None` if `sel` has a
/// wildcard argument or no invariant parameter.
fn without_variant_args(t: &mut Typer, sel: TypeId) -> Option<TypeId> {
    let sel = t.strip_null(sel);
    let sel = t.dealiased(sel);
    let sel = t.u.widen(sel);
    if has_wildcard(t.u, sel) {
        return None;
    }
    let (tycon, args) = t.u.applied(sel).map(|(tycon, args)| (tycon, args.to_vec()))?;
    let class = match t.is_opaque_ref(tycon) {
        true => t.referenced(tycon)?,
        false => t.u.class_symbol(tycon)?,
    };
    let variances = t.u.variances(class);
    if variances.len() != args.len() || variances.iter().all(|&v| v != 0) {
        return None;
    }
    let any = t.u.intern_type(Type::Bounds(tasty::NOTHING, tasty::ANY));
    let args: Vec<_> = args.iter().zip(&variances).map(|(&a, &v)| if v == 0 { a } else { any }).collect();
    Some(t.u.intern_applied(tycon, &args))
}
