// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Dependent function types `FunctionN[A, B'] { def apply(x: A): B }`: made from a method's
//! parameters and result (`toFunctionType`), and taken apart.

use super::Typer;
use super::non_dependent::non_dependent_approx;
use names::nme;
use tasty::{Binder, NameId, SymbolId, Type, TypeId, Universe};

/// The parameter types and result of an `apply`, and the binder and names of its parameters.
pub type ApplyParts = ((Vec<TypeId>, TypeId), (Binder, Vec<NameId>));

impl Typer<'_> {
    /// The parameter types and result of the `apply` refining dependent function type `t` of `n`
    /// parameters, a context function type if `contextual`, and the binder and names of its
    /// parameters.
    pub fn dependent_function_parts(&mut self, t: TypeId, n: usize, contextual: bool) -> Option<ApplyParts> {
        let t = self.zonk(t);
        let t = self.u.dealias(t);
        let Type::Refined(parent, name, info) = *self.u.ty(t) else { return None };
        let Type::Method { binder, params, result, .. } = *self.u.ty(info) else {
            return None;
        };
        let parent_parts = match contextual {
            true => self.context_function_parts(parent),
            false => self.function_parts(parent, n),
        };
        let params = self.u.params_of(params);
        if self.u.name(name) != nme::APPLY || params.len() != n || parent_parts.is_none() {
            return None;
        }
        let (names, types) = params.iter().copied().unzip();
        Some(((types, result), (binder, names)))
    }

    /// The parameters and result of the `apply` of dependent context function type `t`.
    pub fn dependent_context_function(&mut self, t: TypeId) -> Option<(Vec<(NameId, TypeId)>, TypeId)> {
        let Type::Refined(parent, name, info) = *self.u.ty(t) else { return None };
        let Type::Method { params, result, .. } = *self.u.ty(info) else { return None };
        self.context_function_parts(parent).filter(|_| self.u.name(name) == nme::APPLY)?;
        Some((self.u.params_of(params).to_vec(), result))
    }

    /// `class[P1, …, B'] { def apply(params): result }` (dotty's `MethodType.toFunctionType`), the
    /// parameters `params` referred to through `binder` in the refinement.
    pub fn dependent_function_of(
        &mut self,
        (class, contextual): (TypeId, bool),
        params: &[SymbolId],
        binder: Binder,
        result: TypeId,
    ) -> TypeId {
        let index = |u: &Universe, t| match *u.ty(t) {
            Type::Sym(None, s) => params.iter().position(|&p| p == s),
            _ => None,
        };
        let types: Vec<TypeId> = params.iter().map(|&p| self.u.info(p)).collect();
        let zonked = self.zonk(result);
        let approx = non_dependent_approx(self.u, zonked, &|u, t| index(u, t).map(|i| types[i]));
        let approx = self.normalized(approx);
        let names: Vec<_> = params.iter().zip(&types).map(|(&p, &t)| (self.u.interned_name(p), t)).collect();
        let result = self.value_param_refs(result, params, binder);
        let method = self.u.intern_method(binder, &names, result, contextual, contextual);
        let mut args = types;
        args.push(approx);
        let core = self.u.intern_applied(class, &args);
        let apply = self.u.intern_name(nme::APPLY);
        self.u.intern_type(Type::Refined(core, apply, method))
    }

    /// Replaces the references to value parameters `params` in `t`, also in its capture sets, by
    /// references to the parameters of method type `binder` (`integrate` of dotty's
    /// `MethodType.fromSymbols`).
    pub fn value_param_refs(&mut self, t: TypeId, params: &[SymbolId], binder: Binder) -> TypeId {
        self.u.map_with_capture_sets(t, &mut |u, part| {
            let Type::Sym(None, s) = *u.ty(part) else { return None };
            let i = params.iter().position(|&p| p == s)?;
            Some(u.intern_type(Type::Param(binder, i as u32)))
        })
    }
}
