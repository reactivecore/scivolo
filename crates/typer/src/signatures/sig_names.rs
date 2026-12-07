// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//! The names of erased types in signatures (dotty's `sigName`).

use crate::tpd::print::symbols::full_name;
use tasty::{Erased, SymbolId, Type, TypeId, Universe};

/// The name of an erased parameter type in a signature: `scala.Int`, `java.lang.String[]`.
pub fn sig_name(u: &mut Universe, t: TypeId, e: &Erased) -> String {
    match e {
        Erased::Prim('R') => "scala.scalanative.runtime.RawPtr".into(),
        Erased::Prim('w') => "scala.scalanative.runtime.RawSize".into(),
        Erased::Prim(c) => format!("scala.{}", prim_name(*c)),
        Erased::Unit => "scala.runtime.BoxedUnit".into(),
        Erased::Nothing => "scala.Nothing".into(),
        Erased::Null => "scala.Null".into(),
        Erased::Array(elem) => {
            let elem_type = array_element(u, t).unwrap_or(t);
            format!("{}[]", sig_name(u, elem_type, elem))
        }
        Erased::Value(_, underlying) => sig_name(u, t, underlying),
        Erased::Class(binary) => {
            let t = unrefined(u, t);
            let found = u.erased_class(t).or_else(|| {
                let widened = u.widen(t);
                let widened = unrefined(u, widened);
                u.erased_class(widened).or_else(|| alias_class(u, widened)).or_else(|| {
                    let r = u.class_ref(binary);
                    u.class_symbol(r)
                })
            });
            let named = |u: &Universe, c: &SymbolId| u.binary_name(*c) == *binary;
            let found = found.filter(|c| named(u, c)).or_else(|| {
                let dealiased = u.dealias(t);
                u.erased_class(dealiased).filter(|c| named(u, c))
            });
            match found.or_else(|| class_in(u, t, binary, 8)) {
                Some(c) => full_name(u, c),
                None => binary.clone(),
            }
        }
    }
}

/// The element type of array type `t`, through aliases and opaque types (`IArray[C]`).
fn array_element(u: &mut Universe, t: TypeId) -> Option<TypeId> {
    let t = unrefined(u, t);
    let t = u.dealias_opaque(t);
    match u.is_array(t) {
        true => u.applied(t).map(|(_, args)| args[0]),
        false => None,
    }
}

/// `t` without its refinements.
pub fn unrefined(u: &Universe, mut t: TypeId) -> TypeId {
    while let Type::Refined(parent, ..) = *u.ty(t) {
        t = parent;
    }
    t
}

/// The class of the right-hand side of the type alias `t` applies, through its type lambda.
fn alias_class(u: &mut Universe, t: TypeId) -> Option<SymbolId> {
    let (tycon, _) = u.applied(t)?;
    let d = u.dealias(tycon);
    let mut result = u.lambda(d)?.result;
    while let Type::Refined(parent, ..) = *u.ty(result) {
        result = parent;
    }
    u.class_symbol(result)
}

/// The class of binary name `binary` that type `t` mentions, or a base class of one, through
/// aliases and opaque types.
fn class_in(u: &mut Universe, t: TypeId, binary: &str, depth: u32) -> Option<SymbolId> {
    let depth = depth.checked_sub(1)?;
    let mut syms = Vec::new();
    u.for_each_part(t, &mut |u, x| syms.extend(u.sym_of(x)));
    for s in syms {
        if u.is_class(s) {
            let base = u.linearization(s).into_iter().find(|&b| u.binary_name(b) == binary);
            if base.is_some() {
                return base;
            }
        }
        if u.is_type_symbol(s) && !u.is_class(s) {
            let info = u.opaque_alias(s).unwrap_or_else(|| u.info(s));
            if let Some(c) = class_in(u, info, binary, depth) {
                return Some(c);
            }
        }
    }
    None
}

fn prim_name(c: char) -> &'static str {
    match c {
        'z' => "Boolean",
        'c' => "Char",
        'b' => "Byte",
        's' => "Short",
        'i' => "Int",
        'j' => "Long",
        'f' => "Float",
        'd' => "Double",
        _ => "?",
    }
}
