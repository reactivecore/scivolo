// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Closures given a single abstract method type (dotty's `typedClosure`, `toSAM`).

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use tasty::{MAX_IMPLEMENTED_ARITY, TypeId};

impl Typer<'_> {
    /// The type a closure of parameter types `params` and result `result` implementing single
    /// abstract method type `parent` gets: `parent` with its type variables instantiated, a
    /// `PartialFunction` of `params` and `result` if `parent` is one left open by the expected
    /// type (dotty's `typedClosure`).
    pub fn closure_parent(
        &mut self,
        parent: TypeId,
        params: &[TypeId],
        result: TypeId,
    ) -> Result<TypeId, &'static str> {
        if self.is_fully_defined(parent) && !self.has_proto_wildcard(parent) {
            return Ok(parent);
        }
        if !self.has_proto_wildcard(parent) {
            self.constrain_by_method(parent, params, result)?;
            return self.fully_defined_as(parent, true);
        }
        let [param] = params[..] else { return Err("underspecified single abstract method type") };
        self.partial_function_of(param, result)
    }

    /// Constrains the type variables of single abstract method type `parent` by a closure of
    /// parameter types `params` and result `result` implementing its method, as `T <: A` for
    /// `(_: A).n` against `ToIntFunction[T]` (dotty's `mt <:< samMeth` in `typedClosure`).
    /// Refuses a closure whose method does not conform, which dotty types as a function.
    fn constrain_by_method(
        &mut self,
        parent: TypeId,
        params: &[TypeId],
        result: TypeId,
    ) -> Result<(), &'static str> {
        let Some(sam) = self.sam_shape(parent, params.len())? else { return Ok(()) };
        let fits = sam.params.iter().zip(params).all(|(&formal, &p)| self.conforms(formal, p))
            && self.conforms(result, sam.result);
        fits.then_some(()).ok_or("closure whose method does not conform to its single abstract method")
    }

    /// Function value `tree` typed as single abstract method type `pt` if it does not conform but
    /// fits the method (dotty's `toSAM`).
    pub fn to_sam(&mut self, tree: TNodeId, pt: TypeId) -> Option<TNodeId> {
        let T::Block { stats, expr } = *self.tpd.tree(tree) else { return None };
        let T::Closure { env, meth, tpt: None } = *self.tpd.tree(expr) else { return None };
        let tpe = self.tpd.tpe(tree);
        if self.u.is_subtype(tpe, pt) {
            return None;
        }
        let n = (0..=MAX_IMPLEMENTED_ARITY).find(|&n| self.function_parts(tpe, n).is_some())?;
        if !self.function_params(pt).is_empty() || self.function_parts(pt, 0).is_some() {
            return None;
        }
        let sam = self.sam_shape(pt, n).ok()??;
        let mut parts = sam.params;
        parts.push(sam.result);
        let fun = self.function_of(parts).ok()?;
        if !self.conforms(tpe, fun) {
            return None;
        }
        let parent = sam.parent;
        let span = self.tpd.span(expr);
        let tpt = Some(self.type_tree(parent, span.start_pos(), false));
        let closure = self.tpd.node(T::Closure { env, meth, tpt }, span, Some(parent), None);
        let span = self.tpd.span(tree);
        Some(self.build().block(stats, closure, span))
    }
}
