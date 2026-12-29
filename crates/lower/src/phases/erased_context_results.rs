// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ContextFunctionResults.scala
//   compiler/src/dotty/tools/dotc/transform/Erasure.scala
//! Context function results with erased parameters: `PolyFunction { def apply(using …): R }`,
//! and the `$direct` name of a flattened method whose context parameters are all erased.

use super::context_library::function_method;
use crate::Lower;
use crate::symbols::has;
use names::name_kinds;
use tasty::tags::PRIVATE;
use tasty::{SymbolId, Type, TypeId};

/// Whether `t` is `PolyFunction { def apply(using …): R }` (dotty's `ContextFunctionType` of a
/// `PolyFunctionOf`).
pub fn is_erased_context_function(l: &mut Lower, t: TypeId) -> bool {
    let t = l.u.dealias(t);
    let info = l.u.poly_function_apply(t);
    info.and_then(|i| l.u.method(i)).is_some_and(|m| m.contextual)
}

/// Names flattened method `m` of type `info` before flattening `<name>$direct` if all
/// parameters of the context functions of its result are erased and it is a trait's or
/// overrides a member (dotty's `contextResultsAreErased`, `Erasure`'s `erasedName`); `m` is in
/// `l.context_results` already.
pub fn rename_direct(l: &mut Lower, m: SymbolId, info: TypeId) {
    let mut t = info;
    while let Type::Poly { result, .. } | Type::Method { result, .. } = *l.u.ty(t) {
        t = result;
    }
    let renamed = l.u.typed_run_name(m) != l.u.symbol(m).run_name();
    if renamed || !all_erased(l, t) {
        return;
    }
    let Some(owner) = l.u.symbol(m).owner else { return };
    let name = l.u.symbol(m).name.clone();
    let site = l.u.this_type(owner);
    let overrides = l.u.linearization(owner).into_iter().skip(1).any(|b| {
        let decls = l.u.decls_named(b, &name);
        decls.into_iter().any(|d| {
            l.u.symbol(d).kind.is_term()
                && !has(l.u, d, PRIVATE)
                && super::overriding_pairs::matching(l, site, m, d)
        })
    });
    if l.u.is_trait(owner) || overrides {
        let direct = name_kinds::direct(l.u.symbol(m).run_name());
        l.u.set_lowered_target(m, &direct);
    }
}

/// Whether the context functions `t` nests take erased parameters only.
fn all_erased(l: &mut Lower, t: TypeId) -> bool {
    let method = function_method(l, t);
    let Some(m) = method.and_then(|m| l.u.method(m)) else { return true };
    let (params, result) = (m.param_types(), m.result);
    params.into_iter().all(|p| l.u.is_erased_param(p)) && all_erased(l, result)
}
