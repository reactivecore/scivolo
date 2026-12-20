// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Signature.scala
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//! Methods' signatures as dotty's `Signature.paramsSig` gives them: the number of type parameters
//! of each type parameter clause and the erased class of each value parameter.

mod sig_names;

use crate::defn::type_ref;
use crate::tpd::print::symbols::full_name;
use sig_names::{sig_name, unrefined};
use tasty::{Binder, Erased, SourceLanguage, SymbolId, Type, TypeId, Universe};

/// The parameter part of the signature of method `s`, e.g. `["1", "java.lang.Object"]`; for the
/// constructor of `java.lang.Enum` without its value parameters, as dotty's `JavaEnumClass`
/// removes them.
pub fn params_sig(u: &mut Universe, s: SymbolId) -> Vec<String> {
    let info = u.info(s);
    let mut parts = seen_params_sig(u, s, info);
    let owner = u.symbol(s).owner;
    if u.is_constructor(s) && owner.is_some_and(|c| full_name(u, c) == crate::defn::JAVA_ENUM) {
        parts.truncate(u.poly(info).map_or(0, |_| 1));
    }
    parts
}

/// The parameter part of the signature of method `s` where its type is `info`, as seen from a prefix.
pub fn seen_params_sig(u: &mut Universe, s: SymbolId, info: TypeId) -> Vec<String> {
    let previous = java_erasure(u, s);
    let parts = info_params_sig(u, info);
    u.set_erasure_language(previous);
    parts
}

/// The parameter part of the signature of method type `t`.
pub fn info_params_sig(u: &mut Universe, mut t: TypeId) -> Vec<String> {
    let mut parts = Vec::new();
    let mut bounds: Vec<(Binder, Vec<TypeId>)> = Vec::new();
    loop {
        match *u.ty(t) {
            Type::Poly { binder, params, result } => {
                let params = u.params_of(params);
                parts.push(params.len().to_string());
                bounds.push((binder, params.iter().map(|&(_, b)| b).collect()));
                t = result;
            }
            Type::Method { params, result, .. } => {
                for i in 0..u.params_of(params).len() {
                    let p = u.params_of(params)[i].1;
                    if u.is_erased_param(p) {
                        continue;
                    }
                    let p = u.upper_bound(p, &bounds);
                    let e = u.erase(p).boxing_unit();
                    let e = u.sig_erasure(e);
                    parts.push(sig_name(u, p, &e));
                }
                t = result;
            }
            _ => return parts,
        }
    }
}

/// Whether the signature of a constructor of class `c` ends in `c`: not for a value class,
/// `*:`, `Array` or `AnyVal`, which erase to something else.
pub fn constructor_results_in_class(u: &mut Universe, c: SymbolId) -> bool {
    let name = full_name(u, c);
    let erased_otherwise = [crate::defn::PAIR, crate::defn::ARRAY, tasty::defn::ANY_VAL];
    u.underlying(c).is_none() && !erased_otherwise.contains(&name.as_str())
}

/// The result part of the signature of method `s`, a constructor's its class (`Product` for
/// `*:`, dotty's `erasePair`; `Object` for `Array`, whose element is generic, dotty's
/// `eraseArray`, and for `AnyVal`, dotty's `specialErasure`) or a value class's underlying type,
/// `None` if `s` is not a method (dotty's `Signature.NotAMethod`).
pub fn result_sig(u: &mut Universe, s: SymbolId) -> Option<String> {
    let info = u.info(s);
    let previous = java_erasure(u, s);
    let sig = info_result_sig(u, info, Some(s));
    u.set_erasure_language(previous);
    sig
}

/// Makes `erase` follow Java's rules if `s` is Java-defined, as dotty's `sigName` erases by the
/// symbol's `SourceLanguage`; returns the previous rules.
fn java_erasure(u: &mut Universe, s: SymbolId) -> SourceLanguage {
    let language = match u.erasure_language(s) {
        SourceLanguage::Java => SourceLanguage::Java,
        _ => u.modes.erasure,
    };
    u.set_erasure_language(language)
}

/// The result part of the signature of type `t`, the info of `s` if given.
pub fn info_result_sig(u: &mut Universe, mut t: TypeId, s: Option<SymbolId>) -> Option<String> {
    let mut method = false;
    let mut bounds: Vec<(Binder, Vec<TypeId>)> = Vec::new();
    while let Some(b) = u.poly(t).or_else(|| u.method(t)) {
        if let Type::Poly { binder, params, .. } = *u.ty(t) {
            bounds.push((binder, u.params_of(params).iter().map(|&(_, b)| b).collect()));
        }
        (t, method) = (b.result, true);
    }
    if !method {
        return None;
    }
    let unit = is_unit(u, t);
    if let Some(s) = s.filter(|&s| u.is_constructor(s)) {
        let c = u.symbol(s).owner?;
        let name = full_name(u, c);
        if name == crate::defn::PAIR {
            return Some(crate::defn::PRODUCT.into());
        }
        if name == crate::defn::ARRAY || name == tasty::defn::ANY_VAL {
            return Some(crate::defn::OBJECT.into());
        }
        if u.underlying(c).is_none() {
            return Some(name);
        }
        t = type_ref(u, c);
    } else {
        t = u.upper_bound(t, &bounds);
    }
    let erased = u.erase(t);
    Some(match u.sig_erasure(erased) {
        Erased::Unit if unit => "scala.Unit".into(),
        e => sig_name(u, t, &e),
    })
}

/// Whether `t` refers to class `Unit` through aliases, annotations and refinements (dotty's
/// `isRef(defn.UnitClass)`), not as a value class over it or a type bounded by it.
fn is_unit(u: &mut Universe, mut t: TypeId) -> bool {
    loop {
        let dealiased = u.dealias(t);
        match unrefined(u, dealiased) {
            next if next == t => {
                let reference = matches!(*u.ty(t), Type::Sym(..) | Type::TypeRef(..));
                let unit = u.class_ref(tasty::defn::UNIT);
                return reference && u.class_symbol(t).is_some_and(|c| u.class_symbol(unit) == Some(c));
            }
            next => t = next,
        }
    }
}

/// The binders of the method types of method `s`'s type if `terms`, else of its poly types,
/// outermost first.
pub fn method_binders(u: &mut Universe, s: SymbolId, terms: bool) -> Vec<Binder> {
    let mut info = u.info(s);
    let mut binders = Vec::new();
    loop {
        let (b, method) = match (u.poly(info), u.method(info)) {
            (Some(b), _) => (b, false),
            (_, Some(b)) => (b, true),
            _ => return binders,
        };
        if method == terms {
            binders.push(b.binder);
        }
        info = b.result;
    }
}
