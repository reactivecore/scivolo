// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ContextFunctionResults.scala
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//! The context functions of a method's result whose parameters its class file has as its own.

use super::{SymbolId, Universe};
use crate::defn::CONTEXT_RESULT_COUNT;
use crate::types::{Type, TypeId};
use names::name_kinds;

impl Universe {
    /// Records that the right-hand side of method `m`, defined outside TASTy with a context
    /// function result, nests `count` context closures.
    pub fn record_context_result_count(&mut self, m: SymbolId, count: usize) {
        self.outside.context_result_counts.insert(m, count);
    }

    /// Determines how many context functions of the result of method `m` are parameter clauses in
    /// its class file (dotty's `contextResultCount`): two for `def m: A ?=> B ?=> C = x`, as its
    /// `@ContextResultCount` says in TASTy, none for an abstract one; `None` if it is defined
    /// outside TASTy and was not recorded.
    pub fn context_result_count(&mut self, m: SymbolId) -> Option<usize> {
        match self.symbol(m).tree.is_some() {
            true => {
                let count = self.annotation_int(m, CONTEXT_RESULT_COUNT);
                Some(count.and_then(|c| usize::try_from(c).ok()).unwrap_or(0))
            }
            false => self.outside.context_result_counts.get(&m).copied(),
        }
    }

    /// Determines method type `info` with the parameters of the first `depth` context functions its
    /// result nests as clauses of its own: `(x: Int)(using x$0: A): B` of `(x: Int): A ?=> B`
    /// (dotty's `integrateContextResults`); `None` if the result nests fewer.
    pub fn integrated_context_results(&mut self, info: TypeId, depth: usize) -> Option<TypeId> {
        let mut result = self.result_type(info);
        let mut methods = Vec::new();
        for _ in 0..depth {
            let method = self.context_function_method(result)?;
            methods.push(self.with_synthetic_names(method));
            result = self.result_type(method);
        }

        let inner = methods.into_iter().rev().reduce(|inner, outer| self.with_final_result(outer, inner));
        Some(inner.map_or(info, |inner| self.with_final_result(info, inner)))
    }

    /// Determines the method type of context function type `t`: `(using A): B` of `A ?=> B`, of
    /// `(x: A) ?=> x.T` and of a function with erased parameters the type of its `apply` (dotty's
    /// `FunctionTypeOfMethod`); also of a match type that reduces to one.
    pub fn context_function_method(&mut self, t: TypeId) -> Option<TypeId> {
        let t = if self.is_context_function_type(t) { t } else { self.try_normalize(t)? };
        if !self.is_context_function_type(t) {
            return None;
        }
        let function = self.dealias(t);
        if let Type::Refined(_, _, info) = *self.ty(function) {
            return self.method(info).is_some().then_some(info);
        }
        let args = self.applied(function)?.1.to_vec();
        let (&result, params) = args.split_last()?;
        let binder = self.fresh_binder();
        let empty = self.intern_name("");
        let params: Vec<_> = params.iter().map(|&p| (empty, p)).collect();
        Some(self.intern_method(binder, &params, result, false, true))
    }

    /// Determines whether the context functions `t` nests take erased parameters only, as those of
    /// `Int throws E` do (dotty's `contextResultsAreErased`).
    pub fn context_params_are_erased(&mut self, t: TypeId) -> bool {
        let method = self.context_function_method(t);
        let Some(m) = method.and_then(|m| self.method(m)) else { return true };
        let (params, result) = (m.param_types(), m.result);
        params.into_iter().all(|p| self.is_erased_param(p)) && self.context_params_are_erased(result)
    }

    /// Makes method type `t` with its parameters named `x$0`, `x$1`, … (a context function's method
    /// type).
    pub fn with_synthetic_names(&mut self, t: TypeId) -> TypeId {
        let Some(m) = self.method(t) else { return t };
        let (binder, result, implicit, contextual) = (m.binder, m.result, m.implicit, m.contextual);
        let params = m.param_types().into_iter().enumerate();
        let params: Vec<_> =
            params.map(|(i, p)| (self.intern_name(&name_kinds::synthetic_param(i)), p)).collect();
        self.intern_method(binder, &params, result, implicit, contextual)
    }

    /// Makes method type `t` with its final result `result`.
    pub fn with_final_result(&mut self, t: TypeId, result: TypeId) -> TypeId {
        let t = match *self.ty(t) {
            Type::Poly { binder, params, result: r } => {
                Type::Poly { binder, params, result: self.with_final_result(r, result) }
            }
            Type::Method { binder, params, result: r, implicit, contextual } => Type::Method {
                binder,
                params,
                result: self.with_final_result(r, result),
                implicit,
                contextual,
            },
            _ => return result,
        };
        self.intern_type(t)
    }
}
