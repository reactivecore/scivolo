// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Function values of another number of parameters than expected (dotty's `protoFormal`).

use super::unknown_params::UNTYPED_PARAM;
use super::{Pt, Typer};
use crate::tpd::TNodeId;
use syntax::ast::NodeId;
use tasty::MAX_IMPLEMENTED_ARITY;

impl Typer<'_> {
    /// Reports `WrongNumberOfParameters` for function value `id` of `params`, one of them without a
    /// type, if `pt` is a function or single abstract method type of another number of parameters,
    /// as for `List((1, 2)).map((x, y, z) => x)`; its error tree. Refuses several parameters where
    /// one is expected whose type may be a tuple (`may_take_tuple`).
    pub fn wrong_parameter_count(&mut self, id: NodeId, params: &[NodeId], pt: Pt) -> Option<TNodeId> {
        if !params.iter().any(|&p| self.is_untyped_param(p)) {
            return None;
        }
        let expected = self.expected_arity(pt).filter(|&n| n != params.len())?;
        if expected == 1 && params.len() > 1 && self.may_take_tuple(pt) {
            return Some(self.unsupported(id, UNTYPED_PARAM));
        }
        Some(self.error(id, super::errors::wrong_number_of_parameters(expected)))
    }

    /// Tells whether the parameter type of function type `pt` is no class type or named tuple of
    /// known elements, so that it may be a tuple the typer does not see, as
    /// `Tuple.InverseMap[T, Option]`.
    fn may_take_tuple(&mut self, pt: Pt) -> bool {
        let Pt::Type(p) = pt else { return false };
        let p = self.var_upper(p);
        let p = self.function_type_in(p).unwrap_or(p);
        let Some((formals, _)) = self.function_parts(p, 1) else { return false };
        let formal = self.zonk(formals[0]);
        let formal = self.u.widen(formal);
        let formal = self.u.dealias(formal);
        self.types().direct_class(formal).is_none() && self.named_tuple_parts(formal).is_none()
    }

    /// Counts the parameters of the function or single abstract method type in `pt`, or in the upper bound
    /// of the type variable it is.
    fn expected_arity(&mut self, pt: Pt) -> Option<usize> {
        let Pt::Type(p) = pt else { return None };
        let p = self.var_upper(p);
        let p = self.function_type_in(p).unwrap_or(p);
        (0..=MAX_IMPLEMENTED_ARITY).find(|&n| {
            self.function_parts(p, n).is_some()
                || self.dependent_function_parts(p, n, false).is_some()
                || self.erased_function_parts(p, n, false).is_some()
                || matches!(self.sam_parts(p, n, true), Ok(Some(_)))
        })
    }
}
