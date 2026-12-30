// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//! The class a union names in a synthesized `ClassTag`, its value classes not unwrapped.

use super::class_tag_erasure::translucent;
use crate::typer::Typer;
use tasty::{SymbolId, Type, TypeId};

/// Finds the class union `tpe` erases to with its value classes kept (dotty's `erasedLub` in
/// `erasure`), that of an intersection by dotty's `erasedGlb`, the other side for `Nothing`:
/// `Some(None)` for `Object`; `None` unless `tpe` is a union of classes other than `Null`.
pub fn union_class(t: &mut Typer<'_>, tpe: TypeId) -> Option<Option<SymbolId>> {
    let Type::Or(a, b, _) = *t.u.ty(tpe) else { return None };
    let side = |t: &mut Typer<'_>, s: TypeId| {
        let mut s = translucent(t, s);
        while let Type::And(a, b) = *t.u.ty(s) {
            let glb = t.u.erased_glb(&[a, b])?;
            s = translucent(t, glb);
        }
        if let Type::Or(..) = t.u.ty(s) {
            return union_class(t, s);
        }
        let widened = t.u.widen(s);
        let widened = t.u.dealias(widened);
        let c = t.u.class_symbol(widened)?;
        (c != t.u.defn().null).then_some(Some(c))
    };
    let nothing = t.u.defn().nothing;
    match (side(t, a)?, side(t, b)?) {
        (Some(c), Some(n)) | (Some(n), Some(c)) if n == nothing => Some(Some(c)),
        (Some(ca), Some(cb)) => Some(t.u.erased_lub_class(ca, cb)),
        _ => Some(None),
    }
}
