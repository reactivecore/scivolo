// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The type of a function value's parameter: declared, or the expected function type's (dotty's
//! `typedFunctionValue`).

use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::flags as f;
use syntax::ast::{NodeId, Tree};
use tasty::{Type, TypeId, TypeVars};

impl Typer<'_> {
    /// The type tree of parameter `p` declared with `tpt`, or `callee`, its type from the callee,
    /// or from `formal`, its type in the expected function type `pt` (`@ErasedParam` kept only if
    /// `p` is an erased parameter of an eta-expansion), its variables instantiated,
    /// those invariant in `pt` improved (`improve_invariant_vars`), a repeated `T*` as `Seq[T]`;
    /// `Ok(None)` if `p` has none, `Err` the refusal.
    pub fn closure_param_tpt(
        &mut self,
        (p, tpt): (NodeId, NodeId),
        (formal, pt): (Option<TypeId>, Pt),
        callee: Option<TypeId>,
        ctx: Ctx,
    ) -> Result<Option<TNodeId>, TNodeId> {
        if !self.is_untyped_param(p) {
            return Ok(Some(self.typed_type(tpt, ctx)));
        }
        if let Some(t) = callee {
            let t = self.seq_of_repeated(t);
            let inferred = formal.is_some_and(|f| !matches!(self.u.ty(f), Type::Wildcard(_)));
            return Ok(Some(self.type_tree(t, self.ast.span(p).end_pos(), inferred)));
        }
        let Some(formal) = formal else { return Ok(None) };
        let formal = self.zonk(formal);
        let flags = match *self.ast.tree(p) {
            Tree::ValDef { mods, .. } => self.ast.modifiers(mods).flags,
            _ => f::EMPTY,
        };
        let synthetic_erased = flags.is(f::ERASED) && flags.is(f::SYNTHETIC);
        let formal = if synthetic_erased { formal } else { self.without_erased_param(formal) };
        let formal = self.u.bounds(formal).map_or(formal, |(lo, _)| lo);
        let fresh = self.constraint.count();
        if let Pt::Type(pt) = pt {
            self.improve_invariant_vars(formal, pt);
        }
        let formal = match self.fully_defined_before(formal, fresh) {
            Ok(t) if !self.has_proto_wildcard(t) => t,
            Ok(_) => return Err(self.unsupported(p, "parameter type left open by the expected type")),
            Err(what) => return Err(self.unsupported(p, what)),
        };
        let formal = self.seq_of_repeated(formal);
        Ok(Some(self.type_tree(formal, self.ast.span(p).end_pos(), true)))
    }

    /// Replaces the wildcards in result type `t` of an expected function type by fresh type
    /// variables within their bounds (dotty's `interpolateWildcards` in `decomposeProtoFunction`).
    pub fn wildcards_interpolated(&mut self, t: TypeId) -> TypeId {
        let mut vars = Vec::new();
        let constraint = &mut self.constraint;
        let mapped = self.u.map_type(t, &mut |u, part| {
            let Type::Wildcard(bounds) = *u.ty(part) else { return None };
            let var = constraint.fresh(u);
            vars.push((var, bounds));
            Some(var)
        });
        for (var, bounds) in vars {
            if let Some((lo, hi)) = bounds.and_then(|b| self.u.bounds(b)) {
                self.conforms(lo, var);
                self.conforms(var, hi);
            }
        }
        mapped
    }

    /// Translates repeated parameter type `T*` to `Seq[T]`, other types unchanged (dotty's
    /// `translateFromRepeated` to a `Seq`).
    pub fn seq_of_repeated(&mut self, t: TypeId) -> TypeId {
        self.repeated_elem(t).and_then(|e| self.seq_of(e)).unwrap_or(t)
    }

    /// The function or single abstract method type in union or intersection
    /// `t`: the one side that has one, both sides of an intersection; `None` for any other type
    /// (dotty's `findFunctionType`).
    pub fn function_type_in(&mut self, t: TypeId) -> Option<TypeId> {
        let z = self.zonk(t);
        let d = self.u.dealias(z);
        let (a, b, and) = match *self.u.ty(d) {
            Type::Or(a, b, _) => (a, b, false),
            Type::And(a, b) => (a, b, true),
            Type::Flexible(u) => return self.function_type_in(u),
            _ => return self.is_function_like(d).then_some(d),
        };
        match (self.function_type_in(a), self.function_type_in(b)) {
            (Some(f), None) | (None, Some(f)) => Some(f),
            (Some(f), Some(g)) if and && f == g => Some(f),
            (Some(f), Some(g)) if and => Some(self.u.intern_type(Type::And(f, g))),
            _ => None,
        }
    }

    /// An uninstantiated type variable deep in the unions and intersections of `t` with a function
    /// or single abstract method type in a bound (dotty's `instantiatableTypeVar`).
    pub fn instantiatable_var(&mut self, t: TypeId) -> Option<TypeId> {
        let z = self.zonk(t);
        let d = self.u.dealias(z);
        match *self.u.ty(d) {
            Type::Or(a, b, _) | Type::And(a, b) => {
                self.instantiatable_var(a).or_else(|| self.instantiatable_var(b))
            }
            Type::Flexible(u) => self.instantiatable_var(u),
            Type::Var(v) => {
                let (lo, hi) = self.constraint.bounds(v);
                (self.has_function_type(lo) || self.has_function_type(hi)).then_some(d)
            }
            _ => None,
        }
    }

    fn has_function_type(&mut self, t: TypeId) -> bool {
        let z = self.zonk(t);
        let d = self.u.dealias(z);
        match *self.u.ty(d) {
            Type::Or(a, b, _) | Type::And(a, b) => self.has_function_type(a) || self.has_function_type(b),
            Type::Flexible(u) => self.has_function_type(u),
            _ => self.is_function_like(d),
        }
    }

    /// Whether `t` is a function or single abstract method type, also one with refinements.
    fn is_function_like(&mut self, t: TypeId) -> bool {
        if self.types().is_function_type(t) || self.context_function_parts(t).is_some() {
            return true;
        }
        let (unrefined, _) = self.u.without_refinements(t);
        if unrefined != t && self.types().is_function_type(unrefined) {
            return false;
        }
        self.u.class_symbol(unrefined).is_some_and(|c| self.sam_method(c).is_some())
    }
}
