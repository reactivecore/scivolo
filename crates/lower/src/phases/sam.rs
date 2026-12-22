// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/config/JavaPlatform.scala
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The abstract methods of a functional interface (dotty's `possibleSamMethods`), whether a
//! class is one, and whether a closure implementing one needs an adapting method
//! (`TypeErasure.additionalAdaptationNeeded`).

use super::local_outer::needs_outer_if_referenced;
use crate::Lower;
use crate::definitions::type_ref;
use names::{name_kinds, nme};
use tasty::tags::INLINE;
use tasty::{Erased, Kind, SymbolId, Type};

/// The abstract methods of `class`, inherited ones too, but those of `Object`: of each name and
/// erased parameters, the one of the first base declaring it, but those a method of an earlier
/// base overrides as members of `class`, super accessors and inline methods.
pub fn abstract_methods(l: &mut Lower, class: SymbolId) -> Vec<SymbolId> {
    let mut seen: Vec<(String, Vec<Erased>)> = Vec::new();
    let mut earlier: Vec<(SymbolId, SymbolId)> = Vec::new();
    let mut out = Vec::new();
    let object = l.u.defn().object;
    let site = type_ref(l.u, class);
    let site = l.u.intern_type(Type::This(site));
    for base in l.u.linearization(class) {
        let function = l.u.full_name(base).starts_with("scala.Function");
        for d in l.u.decls(base).unwrap_or_default() {
            let s = l.u.symbol(d);
            let specialized = function && name_kinds::is_specialized(&s.name, nme::APPLY);
            let skipped = s.flags.has(INLINE) || name_kinds::is_super_accessor(&s.name);
            if s.kind != Kind::Def || s.name == nme::CONSTRUCTOR || specialized || skipped {
                continue;
            }
            let abstract_ = match s.tree.is_some() {
                true => l.u.body(d).is_none(),
                false => l.u.is_deferred(d),
            };
            let key = (s.name.clone(), l.u.erased_method(d).0);
            let same_name: Vec<SymbolId> = earlier
                .iter()
                .filter(|&&(m, b)| b != base && l.u.symbol(m).name == key.0)
                .map(|&(m, _)| m)
                .collect();
            let overridden = same_name.into_iter().any(|m| l.u.info_matches(site, m, d));
            if seen.contains(&key) || overridden {
                continue;
            }
            earlier.push((d, base));
            let any = l.u.defn().any;
            let object_decls = [object, any].into_iter().flat_map(|c| l.u.decls_named(c, &key.0));
            let in_object =
                object_decls.collect::<Vec<_>>().into_iter().any(|o| l.u.erased_method(o).0 == key.1);
            seen.push(key);
            if abstract_ && base != object && !in_object {
                out.push(d);
            }
        }
    }
    out
}

/// The class of JS functions, whose subclasses stay closures on Scala.js.
const JS_FUNCTION: &str = "scala.scalajs.js.Function";

/// Whether the superclass of class `c` is `js.Function`.
pub fn extends_js_function(l: &mut Lower, c: SymbolId) -> bool {
    let superclass = l.u.linearization(c).into_iter().skip(1).find(|&b| !l.u.is_trait(b));
    superclass.is_some_and(|s| l.u.full_name(s) == JS_FUNCTION)
}

/// Whether closures of single abstract method class `c` stay closures (dotty's
/// `JavaPlatform.isSam`): a trait without initialization, fields nor super accessors, of
/// superclass `Object`, needing no outer instance, whose directly inherited traits have no
/// initialization and no abstract methods but its method, whose erasure needs no adapting to that
/// of a method it overrides (`samExpansionNotNeeded`). On Scala.js, a `FunctionN` class or a class
/// whose superclass is `js.Function` (`SJSPlatform.isSam`).
pub fn is_platform_sam(l: &mut Lower, c: SymbolId) -> bool {
    if l.backend == crate::Backend::Js {
        return extends_js_function(l, c) || super::function_classes::function_class_arity(l, c).is_some();
    }
    if !l.u.is_trait(c) || !l.u.no_inits(c) || needs_outer_if_referenced(l, c) {
        return false;
    }
    let bases = l.u.linearization(c);
    let (object, any) = (l.u.defn().object, l.u.defn().any);
    let superclass = bases[1..].iter().copied().find(|&b| !l.u.is_trait(b)).unwrap_or(object);
    if superclass != object {
        return false;
    }
    let parents: Vec<SymbolId> = l.u.parents(c).into_iter().filter_map(|p| l.u.class_symbol(p)).collect();
    let traits: Vec<SymbolId> = parents.into_iter().filter(|&p| l.u.is_trait(p)).collect();
    if !traits.iter().all(|&t| l.u.no_inits(t)) {
        return false;
    }
    let decls: Vec<SymbolId> = bases
        .iter()
        .filter(|&&b| b != object && b != any)
        .flat_map(|&b| l.u.decls(b).unwrap_or_default())
        .collect();
    let is_field = |d| {
        let s = l.u.symbol(d);
        matches!(s.kind, Kind::Val | Kind::Param) && !s.name.starts_with(nme::LOCAL_DUMMY_PREFIX)
    };
    let super_accessor = |d| name_kinds::is_super_accessor(&l.u.symbol(d).name);
    if decls.iter().any(|&d| super_accessor(d)) || decls.into_iter().any(is_field) {
        return false;
    }
    let [sam] = abstract_methods(l, c)[..] else { return false };
    let name = l.u.symbol(sam).name.clone();
    for t in traits {
        if abstract_methods(l, t).into_iter().any(|m| l.u.symbol(m).name != name) {
            return false;
        }
    }
    let (params, result) = l.u.erased_method(sam);
    for b in bases {
        for m in l.u.decls_named(b, &name) {
            let (p, r) = l.u.erased_method(m);
            if p.len() == params.len() && adaptation_needed(&params, &result, &p, &r) != (false, false) {
                return false;
            }
        }
    }
    true
}

/// Whether the semi-erased parameters `impl_params` and result `impl_result` of a closure's
/// method need adapting to those of its abstract method, `sam_params` and `sam_result`.
pub fn adaptation_needed(
    impl_params: &[Erased],
    impl_result: &Erased,
    sam_params: &[Erased],
    sam_result: &Erased,
) -> (bool, bool) {
    let class = |e: &Erased| (!matches!(e, Erased::Value(..) | Erased::Array(_))).then(|| e.clone());
    let same = |a: &Erased, b: &Erased| class(a) == class(b);
    let params = impl_params.iter().zip(sam_params).any(|(i, s)| {
        !same(i, s)
            && (matches!(i, Erased::Value(..) | Erased::Unit)
                || i.is_primitive()
                || matches!(s, Erased::Array(_)))
    });
    let result = !same(impl_result, sam_result) && matches!(impl_result, Erased::Value(..) | Erased::Unit);
    (params, result)
}
