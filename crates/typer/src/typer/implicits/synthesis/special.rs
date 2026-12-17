// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Synthesizer.scala
//! The special classes an expected type derives from and its base types of them that the
//! synthesized argument has (dotty's `specialHandlers`, `tryAll`).

use super::SYNTHESIZED;
use crate::typer::Typer;
use tasty::{SymbolId, Type, TypeId, Universe};

/// A special class an expected type derives from.
#[derive(Clone, Copy)]
pub struct Special {
    pub class: SymbolId,
    /// Its full name, one of `SYNTHESIZED`.
    pub name: &'static str,
}

/// Lists the classes of `SYNTHESIZED` that `formal` derives from, in its order, e.g. `ClassTag`
/// for `ClassTag[Int] & Serializable`, `Mirror.Product` and `Mirror` for `Mirror.ProductOf[P]`.
pub fn special_classes(u: &mut Universe, formal: TypeId) -> Vec<Special> {
    let mut found = Vec::new();
    for class in u.base_classes(formal) {
        let simple = u.symbol(class).name.as_str();
        if !SYNTHESIZED.iter().any(|s| s.rsplit('.').next() == Some(simple)) {
            continue;
        }
        let full = u.full_name(class);
        if let Some(&name) = SYNTHESIZED.iter().find(|&&s| s == full) {
            found.push(Special { class, name });
        }
    }
    found.sort_by_key(|s| SYNTHESIZED.iter().position(|&n| n == s.name));
    found
}

/// Determines the base type of `formal` of class `class` with the refinements of `formal` on top,
/// if it conforms to `formal`, constraining type variables only then (dotty's
/// `baseWithRefinements` and the subtype test of `tryAll`); `None` where `formal` does not derive
/// from `class` or its base type does not conform, as `ClassTag[Int]` to `ClassTag[Int] & Runnable`.
pub fn conforming_base(t: &mut Typer<'_>, formal: TypeId, class: SymbolId) -> Option<TypeId> {
    let base = with_refinements(t.u, formal, class)?;
    (base == formal || t.conforms_or_undo(base, formal)).then_some(base)
}

/// The base type of `formal` of class `class`, the refinements of `formal` kept.
fn with_refinements(u: &mut Universe, formal: TypeId, class: SymbolId) -> Option<TypeId> {
    let formal = u.dealias(formal);
    match *u.ty(formal) {
        Type::Refined(parent, name, info) => {
            let base = with_refinements(u, parent, class)?;
            Some(u.intern_type(Type::Refined(base, name, info)))
        }
        _ => u.base_type(formal, class),
    }
}
