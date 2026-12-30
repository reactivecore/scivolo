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

    /// Function value `tree`, also one after statements, typed as single abstract method type `pt`
    /// if it does not conform but fits the method (dotty's `blockEndingInClosure`, `toSAM`).
    pub fn to_sam(&mut self, tree: TNodeId, pt: TypeId) -> Option<TNodeId> {
        let T::Block { expr: mut end, .. } = *self.tpd.tree(tree) else { return None };
        while let T::Block { expr, .. } = *self.tpd.tree(end) {
            end = expr;
        }
        let T::Closure { env, tpt: None, .. } = *self.tpd.tree(end) else { return None };
        if !self.tpd.items(env).is_empty() {
            return None;
        }
        let parent = self.sam_parent(self.tpd.tpe(tree), pt)?;
        Some(self.closure_of(tree, parent))
    }

    /// Function value `tree` with its closure given type `parent`.
    fn closure_of(&mut self, tree: TNodeId, parent: TypeId) -> TNodeId {
        let span = self.tpd.span(tree);
        match *self.tpd.tree(tree) {
            T::Block { stats, expr } => {
                let expr = self.closure_of(expr, parent);
                self.build().block(stats, expr, span)
            }
            T::Closure { env, meth, .. } => {
                let tpt = Some(self.type_tree(parent, span.start_pos(), false));
                self.tpd.node(T::Closure { env, meth, tpt }, span, Some(parent), None)
            }
            _ => tree,
        }
    }

    /// Determines the type a function value of type `tpe` gets where a `pt` is expected: that of
    /// the single abstract method of `pt`; `None` if `tpe` conforms to `pt` or does not fit the
    /// method, one with `using` parameters if and only if `tpe` is a context function type (dotty's
    /// `toSAM`).
    pub fn sam_parent(&mut self, tpe: TypeId, pt: TypeId) -> Option<TypeId> {
        if self.u.is_subtype(tpe, pt) {
            return None;
        }
        let context = self.context_function_parts(tpe).map(|(params, _)| params.len());
        let n = context
            .or_else(|| (0..=MAX_IMPLEMENTED_ARITY).find(|&n| self.function_parts(tpe, n).is_some()))?;
        if !self.function_params(pt).is_empty() || self.function_parts(pt, 0).is_some() {
            return None;
        }
        let plain = self.sam_shape(pt, n).ok()?.filter(|_| context.is_none());
        let sam = match plain {
            Some(sam) => sam,
            None => self.implicit_sam(pt).ok()??,
        };
        if !sam.fits || sam.params.len() != n || sam.contextual != context.is_some() {
            return None;
        }
        let mut parts = sam.params;
        parts.push(sam.result);
        let fun = self.function_of_kind(parts, sam.contextual).ok()?;
        (self.conforms(tpe, fun) && self.conforms(sam.parent, pt)).then_some(sam.parent)
    }
}
