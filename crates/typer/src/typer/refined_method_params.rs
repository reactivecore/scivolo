//! Parameters of a method that a refinement declares, in the result of an application.

use super::Typer;
use tasty::{Binder, NameId, SymbolId, TypeId};

impl Typer<'_> {
    /// Replaces in result `t` of the clause `params` of binder `binder` the references to the
    /// parameters of a refinement's method, whose symbols `method` (the class member the
    /// application selects) does not own, by references to the clause's parameters.
    pub fn refined_params_as_refs(
        &mut self,
        t: TypeId,
        (binder, params): (Binder, &[(NameId, TypeId)]),
        method: Option<SymbolId>,
    ) -> TypeId {
        let names: Vec<NameId> = params.iter().map(|&(n, _)| n).collect();
        if self.mentions_clause_params(t, (binder, &names), method) {
            return t;
        }
        self.u.param_syms_as_refs(t, params, binder)
    }
}
