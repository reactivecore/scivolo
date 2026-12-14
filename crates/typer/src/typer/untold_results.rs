// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala
//! Result types of dependent applications whose arguments are not known per parameter: lifted or
//! repeated ones.

use super::Typer;
use super::dependent_params::{clause_param, singleton_args};
use super::param_substitution::substituted;
use crate::tpd::TNodeId;
use tasty::{Binder, NameId, SymbolId, Type, TypeId, Universe};

impl Typer<'_> {
    /// The result type of method `f` of method `method` after its arguments were lifted, its
    /// false dependencies dealiased; `None` if it still refers to a parameter but in capture sets,
    /// or in annotation arguments of a method with repeated parameters.
    pub fn lifted_result(&mut self, f: TNodeId, method: Option<SymbolId>) -> Option<TypeId> {
        let tpe = self.tpd.tpe(f);
        let info = self.method_info(tpe).unwrap_or(tpe);
        let Type::Method { binder, params, result, .. } = *self.u.ty(info) else { return None };
        let params = self.u.params_of(params).to_vec();
        let result = self.without_false_deps(result, (binder, &params), method);
        if !self.mentions_params(result, binder, method) {
            return Some(result);
        }
        let names: Vec<NameId> = params.iter().map(|&(n, _)| n).collect();
        let repeated = params.last().is_some_and(|&(_, p)| self.repeated_param_elem(p).is_some());
        let param = |u: &Universe, part| clause_param(u, part, (binder, &names), method).is_some();
        if !repeated && self.u.any_mapped_part(result, &mut |u, part| param(u, part)) {
            return None;
        }
        self.result_of_untold_sets(result, (binder, &params), method, &[])
    }

    /// Result `t` of an application whose arguments are not known per parameter, its references
    /// to the parameters `params` of binder `binder`, all in capture sets and annotation arguments,
    /// replaced by what the first arguments `known` give (`singleton_args`), the others by skolems
    /// of the parameters' types, which a pickled set refuses; `None` if `t` refers to them
    /// elsewhere.
    pub fn result_of_untold_sets(
        &mut self,
        t: TypeId,
        (binder, params): (Binder, &[(NameId, TypeId)]),
        method: Option<SymbolId>,
        known: &[TNodeId],
    ) -> Option<TypeId> {
        let names: Vec<NameId> = params.iter().map(|&(n, _)| n).collect();
        let param = |u: &Universe, part: TypeId| clause_param(u, part, (binder, &names), method);
        if self.u.any_part(t, &mut |u, part| param(u, part).is_some()) {
            return None;
        }
        let fixed = params.iter().filter(|&&(_, p)| self.repeated_param_elem(p).is_none()).count();
        let known: Vec<TypeId> = known.iter().take(fixed).map(|&a| self.tpd.tpe(a)).collect();
        let mut args = singleton_args(self.u, t, (binder, &names), method, &known);
        for &(_, p) in &params[args.len()..] {
            let value = self.u.by_name(p).unwrap_or(p);
            args.push(self.u.fresh_skolem(value));
        }
        Some(substituted(self.u, t, &param, &args))
    }
}
