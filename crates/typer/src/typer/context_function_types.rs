// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The parts of context function types.

use super::context_functions::MAX_NESTING;
use super::dependent_params::mentions_params;
use super::function_types::Parts;
use super::type_ops::TypeOps;
use names::{nme, tpnme};
use tasty::{Type, TypeId};

impl TypeOps<'_> {
    /// Splits `t` into its parameter and result types if it is a `ContextFunctionN`, possibly
    /// refined by an `apply` whose result does not refer to its parameters (dotty's
    /// `dropDependentRefinement`).
    pub fn context_function_parts(&mut self, t: TypeId) -> Option<Parts> {
        let z = self.zonk(t);
        let d = self.u.dealias(z);
        if let Type::Refined(parent, name, info) = *self.u.ty(d)
            && self.u.name(name) == nme::APPLY
            && let Type::Method { binder, result, .. } = *self.u.ty(info)
            && !mentions_params(self.u, result, binder, None)
        {
            return self.applied_function(parent, tpnme::CONTEXT_FUNCTION);
        }
        self.applied_function(t, tpnme::CONTEXT_FUNCTION)
    }

    /// Determines the result of context function type `t`, also of one with erased parameters,
    /// `PolyFunction { def apply(using params): result }`, whose result does not refer to them.
    pub fn context_function_result(&mut self, t: TypeId) -> Option<TypeId> {
        if let Some((_, result)) = self.context_function_parts(t) {
            return Some(result);
        }
        let z = self.zonk(t);
        let d = self.u.dealias(z);
        let info = self.u.poly_function_apply(d)?;
        let Type::Method { binder, result, .. } = *self.u.ty(info) else { return None };
        let contextual = self.u.method(info).is_some_and(|m| m.contextual);
        (contextual && !mentions_params(self.u, result, binder, None)).then_some(result)
    }

    /// Replaces context function type `t` by its result, repeatedly (dotty's `normalize` of a
    /// value type).
    pub fn context_result(&mut self, mut t: TypeId) -> TypeId {
        for _ in 0..MAX_NESTING {
            let class = self.u.class_symbol(t).map(|c| self.u.symbol(c));
            if class.is_some_and(|c| {
                !c.name.starts_with(tpnme::CONTEXT_FUNCTION) && c.name != tpnme::POLY_FUNCTION
            }) {
                break;
            }
            let Some(result) = self.context_function_result(t) else { break };
            t = result;
        }
        t
    }
}
