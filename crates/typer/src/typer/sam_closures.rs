// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Closures given a single abstract method type (dotty's `typedClosure`, `toSAM`).

use super::{Refusal, Typer};
use crate::tpd::{TNodeId, Tree as T};
use tasty::{MAX_IMPLEMENTED_ARITY, TypeId};

impl Typer<'_> {
    /// The type a closure of parameter types `params` and result `result` implementing single
    /// abstract method type `parent` gets: `parent` with its type variables instantiated, a
    /// `PartialFunction` of `params` and `result` if `parent` is one left open by the expected
    /// type (dotty's `typedClosure`); `None` if the closure's method does not conform to the
    /// single abstract method, as `(_: A).n` against `ToIntFunction[B]`.
    pub fn closure_parent(
        &mut self,
        parent: TypeId,
        params: &[TypeId],
        result: TypeId,
    ) -> Result<Option<TypeId>, Refusal> {
        if self.has_proto_wildcard(parent) {
            let [param] = params[..] else {
                return Err(Refusal::gap("underspecified single abstract method type"));
            };
            return self.partial_function_of(param, result).map(Some);
        }

        let defined = self.is_fully_defined(parent);
        if !self.constrain_by_method(parent, params, (!defined).then_some(result))? {
            return Ok(None);
        }
        if defined {
            return Ok(Some(parent));
        }
        self.fully_defined_as(parent, true).map(Some)
    }

    /// Checks whether a closure of parameter types `params` and result `result`, if given,
    /// implements the single abstract method of `parent`, constraining its type variables, as
    /// `T <: A` for `(_: A).n` against `ToIntFunction[T]` (dotty's `mt <:< samMeth` in
    /// `typedClosure`); the constraint unchanged if not.
    fn constrain_by_method(
        &mut self,
        parent: TypeId,
        params: &[TypeId],
        result: Option<TypeId>,
    ) -> Result<bool, Refusal> {
        let Some(sam) = self.sam_shape(parent, params.len())? else { return Ok(true) };
        let fits = self.constraining(|t| {
            let params_fit = sam.params.iter().zip(params).all(|(&formal, &p)| {
                let formal = t.u.from_repeated(formal);
                t.conforms(formal, p)
            });
            (params_fit && result.is_none_or(|r| t.conforms(r, sam.result))).then_some(())
        });
        Ok(fits.is_some())
    }

    /// Function value `tree` typed as single abstract method type `pt` if it does not conform but
    /// fits the method (dotty's `toSAM`).
    pub fn to_sam(&mut self, tree: TNodeId, pt: TypeId) -> Option<TNodeId> {
        let T::Block { stats, expr } = *self.tpd.tree(tree) else { return None };
        let T::Closure { env, meth, tpt: None } = *self.tpd.tree(expr) else { return None };
        let parent = self.sam_parent(self.tpd.tpe(tree), pt)?;
        let span = self.tpd.span(expr);
        let tpt = Some(self.type_tree(parent, span.start_pos(), false));
        let closure = self.tpd.node(T::Closure { env, meth, tpt }, span, Some(parent), None);
        let span = self.tpd.span(tree);
        Some(self.build().block(stats, closure, span))
    }

    /// Determines the type a function value of type `tpe` gets where a `pt` is expected: that of
    /// the single abstract method of `pt`; `None` if `tpe` conforms to `pt` or does not fit the
    /// method (dotty's `toSAM`).
    pub fn sam_parent(&mut self, tpe: TypeId, pt: TypeId) -> Option<TypeId> {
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
        self.conforms(tpe, fun).then_some(sam.parent)
    }
}
