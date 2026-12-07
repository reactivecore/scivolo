// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Signature.scala
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//! Methods' signatures as dotty's `Signature.paramsSig` gives them: the number of type parameters
//! of each type parameter clause and the erased class of each value parameter.

use crate::defn::type_ref;
use crate::tpd::print::symbols::full_name;
use tasty::{Binder, Erased, SymbolId, Type, TypeId, Universe};

/// The parameter part of the signature of method `s`, e.g. `["1", "java.lang.Object"]`; for the
/// constructor of `java.lang.Enum` without its value parameters, as dotty's `JavaEnumClass`
/// removes them.
pub fn params_sig(u: &mut Universe, s: SymbolId) -> Vec<String> {
    let info = u.info(s);
    let mut parts = info_params_sig(u, info);
    let owner = u.symbol(s).owner;
    if u.is_constructor(s) && owner.is_some_and(|c| full_name(u, c) == crate::defn::JAVA_ENUM) {
        parts.truncate(u.poly(info).map_or(0, |_| 1));
    }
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
                let his = params.iter().map(|&(_, b)| upper_bound(u, b)).collect();
                bounds.push((binder, his));
                t = result;
            }
            Type::Method { params, result, .. } => {
                for i in 0..u.params_of(params).len() {
                    let p = u.params_of(params)[i].1;
                    if u.is_erased_param(p) {
                        continue;
                    }
                    let p = to_erase(u, p, &bounds);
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
    info_result_sig(u, info, Some(s))
}

/// The result part of the signature of type `t`, the info of `s` if given.
pub fn info_result_sig(u: &mut Universe, mut t: TypeId, s: Option<SymbolId>) -> Option<String> {
    let mut method = false;
    let mut bounds: Vec<(Binder, Vec<TypeId>)> = Vec::new();
    while let Some(b) = u.poly(t).or_else(|| u.method(t)) {
        if let Type::Poly { binder, params, .. } = *u.ty(t) {
            let his = u.params_of(params).iter().map(|&(_, b)| upper_bound(u, b)).collect();
            bounds.push((binder, his));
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
        t = to_erase(u, t, &bounds);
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

/// The name of an erased parameter type in a signature: `scala.Int`, `java.lang.String[]`.
fn sig_name(u: &mut Universe, t: TypeId, e: &Erased) -> String {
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
fn unrefined(u: &Universe, mut t: TypeId) -> TypeId {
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

fn upper_bound(u: &Universe, b: TypeId) -> TypeId {
    u.bounds(b).map_or(b, |(_, hi)| hi)
}

/// `t` with references to the type parameters of polymorphic types `bounds` replaced by their
/// upper bounds, as erasure sees them, through bounds of bounds, as `DD[Y] <: CC[Y]` by
/// `CC[X] <: Iterable[X]`; a parameter within its own bound, as `A <: Comparable[A]`, is kept.
fn bounded(u: &mut Universe, t: TypeId, bounds: &[(Binder, Vec<TypeId>)]) -> TypeId {
    bounded_outside(u, t, bounds, &mut Vec::new())
}

/// `bounded` of `t` within the bounds of the parameters `entered`, which it keeps.
fn bounded_outside(
    u: &mut Universe,
    t: TypeId,
    bounds: &[(Binder, Vec<TypeId>)],
    entered: &mut Vec<(Binder, u32)>,
) -> TypeId {
    u.map_type(t, &mut |u, x| {
        let (b, i) = u.param_ref(x)?;
        let his = &bounds.iter().find(|(binder, _)| *binder == b)?.1;
        let hi = *his.get(i as usize)?;
        if entered.contains(&(b, i)) {
            return Some(x);
        }
        entered.push((b, i));
        let bounded = bounded_outside(u, hi, bounds, entered);
        entered.pop();
        Some(bounded)
    })
}

/// Type `t` of a method's signature as erasure sees it: a reference to a type parameter of
/// polymorphic types `bounds` as its upper bound, one within `t` as a wildcard of that bound, an
/// application of one within `t` (`F[Int]`) as a wildcard of its bound applied (dotty's
/// `translucentSuperType`), which keeps an array of it generic if no JVM array holds that.
fn to_erase(u: &mut Universe, t: TypeId, bounds: &[(Binder, Vec<TypeId>)]) -> TypeId {
    if u.param_ref(t).is_some() {
        return bounded(u, t, bounds);
    }
    wildcards(u, t, bounds, true)
}

/// `t` with the references to type parameters of `bounds` as wildcards of their bounds, and if
/// `reduce` their applications as wildcards of their bounds applied, once, as an application in
/// its own bound (`CC[X] <: Ops[X, CC, CC[X]]`) is not applied again.
fn wildcards(u: &mut Universe, t: TypeId, bounds: &[(Binder, Vec<TypeId>)], reduce: bool) -> TypeId {
    u.map_type(t, &mut |u, x| {
        if reduce
            && let Some((tycon, args)) = u.applied(x).map(|(c, a)| (c, a.to_vec()))
            && u.param_ref(tycon).is_some()
            && let hi = bounded(u, tycon, bounds)
            && u.lambda(hi).is_some()
        {
            let applied = u.intern_applied(hi, &args);
            let reduced = u.beta_reduced(applied);
            let reduced = wildcards(u, reduced, bounds, false);
            let hi = u.bounds(reduced).map_or(reduced, |(_, hi)| hi);
            return Some(u.intern_type(Type::Bounds(tasty::NOTHING, hi)));
        }
        u.param_ref(x)?;
        let hi = bounded(u, x, bounds);
        Some(u.intern_type(Type::Bounds(tasty::NOTHING, hi)))
    })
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
