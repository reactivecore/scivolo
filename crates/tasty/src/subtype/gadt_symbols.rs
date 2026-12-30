use super::{Changes, Mark, TypeVars};
use crate::Universe;
use crate::types::{TypeId, VarId};

/// A constraint whose variables stand for the type symbols of the GADT constraint, as the type
/// binds of an inline match or quote pattern do (`TypeVars::gadt_symbols`).
pub struct GadtSymbols<'v>(pub &'v mut dyn TypeVars);

impl TypeVars for GadtSymbols<'_> {
    fn instance(&self, v: VarId) -> Option<TypeId> {
        self.0.instance(v)
    }
    fn add_lower(&mut self, u: &mut Universe, v: VarId, lo: TypeId) -> bool {
        self.0.add_lower(u, v, lo)
    }
    fn add_upper(&mut self, u: &mut Universe, v: VarId, hi: TypeId) -> bool {
        self.0.add_upper(u, v, hi)
    }
    fn bounds(&self, v: VarId) -> (TypeId, TypeId) {
        self.0.bounds(v)
    }
    fn declared_hi(&self, v: VarId) -> TypeId {
        self.0.declared_hi(v)
    }
    fn harden(&mut self, v: VarId) {
        self.0.harden(v)
    }
    fn frozen(&self) -> bool {
        self.0.frozen()
    }
    fn gadt_symbols(&self) -> bool {
        true
    }
    fn mark(&self) -> Mark {
        self.0.mark()
    }
    fn rollback(&mut self, m: Mark) {
        self.0.rollback(m)
    }
    fn changes_since(&self, m: Mark) -> Changes {
        self.0.changes_since(m)
    }
    fn redo(&mut self, changes: Changes) {
        self.0.redo(changes)
    }
    fn free_var_ids(&self) -> u32 {
        self.0.free_var_ids()
    }
    fn set_necessary(&mut self, necessary: bool) -> bool {
        self.0.set_necessary(necessary)
    }
}
