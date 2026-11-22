//! The type members a comparison with refinements inside a type looks up, completed before it.

use super::Typer;
use crate::symbols::Completion;
use tasty::{NameId, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Completes the pending members of the classes in `tpe` that refinements in `pt` name,
    /// also inside type arguments and aliases, as `ThisName` of `LambdaParam` in
    /// `List[LambdaParam] <: List[ParamInfo { type ThisName = TypeName }]` (dotty completes a
    /// member on its first lookup); whether it completed one.
    pub fn completed_refined_members(&mut self, tpe: TypeId, pt: TypeId) -> bool {
        let mut names: Vec<NameId> = Vec::new();
        self.u.map_type(pt, &mut |u, part| {
            let dealiased = u.dealias(part);
            if let Type::Refined(_, n, _) = *u.ty(dealiased) {
                names.push(n);
            }
            None
        });
        if names.is_empty() {
            return false;
        }

        let mut classes: Vec<SymbolId> = Vec::new();
        let widened = self.u.widen(tpe);
        self.u.map_type(widened, &mut |u, part| {
            classes.extend(u.class_symbol(part));
            None
        });
        let mut pending = Vec::new();
        for (c, &n) in classes.iter().flat_map(|c| names.iter().map(move |n| (*c, n))) {
            for m in self.u.member(c, n) {
                if matches!(self.syms.completions.get(&m), Some(Completion::Pending { .. })) {
                    pending.push(m);
                }
            }
        }
        pending.iter().for_each(|&m| self.complete(m));
        !pending.is_empty()
    }
}
