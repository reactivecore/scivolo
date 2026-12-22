// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala

use crate::constraint::meet;
use tasty::{NOTHING, SymbolId, Type, TypeId, Universe};

/// Determines the bounds of class type parameter `p` selected on `pre` (dotty's `argDenot`): the
/// argument `pre`'s type gives it from both sides, or a wildcard argument's bounds intersected
/// with those `p` declares (dotty's `TypeBounds.&`); for a parameter of a JDK class, the upper
/// bound `Any` javalib declares is the class file's `<FromJavaObject>`. Declared bounds that
/// refer to a parameter of `p`'s class (`B <: List[A]`, `E <: Enum[E]`) are not used, as dotty
/// avoids them. For `s: Supplier[?]`, `s.T` is bounded by `<FromJavaObject>`.
pub fn class_param_bounds(u: &mut Universe, pre: TypeId, p: SymbolId) -> Option<(TypeId, TypeId)> {
    let selected = u.intern_type(Type::Sym(Some(pre), p));
    let arg = crate::typer::seen_from::class_param_arg(u, selected)?;
    let Some((lo, hi)) = u.bounds(arg) else { return Some((arg, arg)) };

    let info = u.info(p);
    let declared = u.bounds(info).filter(|&(plo, phi)| !refers_to_class_params(u, p, plo, phi));
    let Some((plo, phi)) = declared else { return Some((lo, hi)) };
    let from_java_object = u.defn().from_java_object;
    let phi = if u.referenced(phi) == Some(from_java_object) { phi } else { u.dealias(phi) };
    let phi = u.java_param_upper(p, phi);

    if u.is_subtype(lo, plo) && u.is_subtype(phi, hi) {
        return Some((plo, phi));
    }
    if u.is_subtype(plo, lo) && u.is_subtype(hi, phi) {
        return Some((lo, hi));
    }
    let nothing = u.defn().nothing;
    let lo = if u.referenced(plo) == Some(nothing) || plo == NOTHING { lo } else { u.lub(lo, plo) };
    Some((lo, meet(u, hi, phi)))
}

/// Tells whether bound `lo` or `hi` of class type parameter `p` refers to a type parameter of
/// `p`'s class.
fn refers_to_class_params(u: &Universe, p: SymbolId, lo: TypeId, hi: TypeId) -> bool {
    let Some(class) = u.symbol(p).owner else { return false };
    let params = u.type_params(class);
    let mut refers = |u: &Universe, part| u.sym_of(part).is_some_and(|s| params.contains(&s));
    u.any_part(lo, &mut refers) || u.any_part(hi, &mut refers)
}
