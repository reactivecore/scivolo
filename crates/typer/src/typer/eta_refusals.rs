//! The eta-expansions of a method reference the typer refuses.

use super::{Refusal, Typer};
use tasty::TypeId;

/// The refusal of a method eta-expanded to an erased function type, as `foo` to
/// `(x: Int, erased y: Int) => Int`.
pub const ERASED_FUNCTION_VALUE: Refusal = Refusal::gap("eta-expansion to an erased function type");
/// The refusal of a method of N parameters eta-expanded to a function of one N-tuple, as
/// `Both.apply` to `((String, Int)) => R`.
pub const UNTUPLED_ETA: Refusal = Refusal::gap("eta-expansion with parameter untupling");

impl Typer<'_> {
    /// Determines why a method of `arity` parameters is not eta-expanded against `pt`, the
    /// expected type or the upper bound of its variable: `pt` is an erased function type, or a
    /// function type of one tuple of `arity` elements.
    pub fn eta_refusal(&mut self, pt: TypeId, arity: usize) -> Option<Refusal> {
        if self.u.poly_function_apply_of(pt).is_some_and(|a| self.u.method(a).is_some()) {
            return Some(ERASED_FUNCTION_VALUE);
        }
        let (params, _) = self.function_parts(pt, 1).filter(|_| arity > 1)?;
        let tuple = self.u.dealias(params[0]);
        let (f, _) = self.u.applied(tuple)?;
        let class = self.u.class_symbol(f)?;
        self.is_tuple_class(class, arity).then_some(UNTUPLED_ETA)
    }
}
