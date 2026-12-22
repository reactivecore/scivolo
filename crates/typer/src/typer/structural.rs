// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Dynamic.scala
//! Structural refinements `{ val a: T; def m(x: A): R }` and selections of their members
//! (dotty's `handleStructural`).

use super::implicits::Goal;
use super::{Pt, Refusal, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::{Type, TypeId};

impl Typer<'_> {
    /// `f.apply` for applied value `f` of type `pre`, which only a term refinement declares as a
    /// method, as `r(1)` for `def r: { def apply(i: Int): String }`, left for `structural_call`;
    /// an error tree if its parameters depend on each other; `None` if no refinement declares one.
    pub fn structural_apply(&mut self, f: TNodeId, pre: TypeId, ctx: Ctx) -> Option<TNodeId> {
        let apply = self.u.intern_name(nme::APPLY);
        let info = self.u.refinement_or_bound_named(pre, apply)?;
        if !matches!(self.u.ty(info), Type::Method { .. }) {
            return None;
        }
        let name = TName { name: self.name(nme::APPLY), is_type: false };
        let span = self.tpd.span(f).to_synthetic();
        if let Err(error) = self.structural_params(info, (name, span.end_pos()), false, ctx) {
            return Some(error);
        }
        Some(self.structural_method(f, name, info, span))
    }

    /// Selection `id` of member `name` of `qual`, which only a term refinement of its type `pre`
    /// declares, `qual` made a `Selectable`: a method left for `structural_call`, a value
    /// `qual.selectDynamic("name").$asInstanceOf$[T]`, as `pt` expects; an error if several
    /// refinements declare it with different parameters or a method's parameters depend on its
    /// parameters (`structural_params`, before its arguments are typed); `None` if none does.
    pub fn structural_select(
        &mut self,
        id: NodeId,
        (qual, pre): (TNodeId, TypeId),
        (name, pt): (TName, Pt),
        ctx: Ctx,
    ) -> Option<TNodeId> {
        let text = self.text(name.name).to_owned();
        if name.is_type {
            return None;
        }
        let n = self.u.intern_name(&text);
        if let Some(error) = self.refinement_overload(id, pre, n, pt) {
            return Some(error);
        }
        let info = match self.u.term_refinement_named(pre, n) {
            Some(info) => info,
            None => {
                self.complete_bounds(pre);
                self.u.refinement_or_bound_named(pre, n)?
            }
        };
        let method = match *self.u.ty(info) {
            Type::Poly { .. } => return Some(self.unsupported(id, "polymorphic structural method")),
            Type::Method { .. } => true,
            _ => false,
        };
        let span = self.ast.span(id);
        if method {
            if let Err(error) = self.structural_params(info, (name, span.end_pos()), false, ctx) {
                return Some(error);
            }
            return Some(self.structural_method(qual, name, info, span));
        }
        if self.dynamic.lhs == Some(id) {
            self.dynamic.lhs_qual = Some(qual);
        }
        let tpe = self.u.intern_type(Type::TermRef(pre, n));
        let selectable = match self.selectable_qual(qual, ctx) {
            Ok(q) => q,
            Err(what) => return Some(self.unsupported(id, what)),
        };
        let (fun, literal) = self.structural_fun(selectable, nme::SELECT_DYNAMIC, &text, span);
        let (apply, _) = self.applied(fun, &[literal]);
        let call = self.typed(apply, Pt::Any, ctx);
        Some(self.structural_cast(span, (qual, call), tpe, ctx))
    }

    /// `qual`, converted to a `Selectable` if it is neither a `Selectable` nor a `Dynamic`.
    pub fn selectable_qual(&mut self, qual: TNodeId, ctx: Ctx) -> Result<TNodeId, Refusal> {
        let selectable = self.u.class_ref(crate::defn::SELECTABLE);
        let dynamic = self.u.class_ref(crate::defn::DYNAMIC);
        let qual_tpe = self.zonk(self.tpd.tpe(qual));
        if self.u.is_subtype(qual_tpe, selectable) || self.u.is_subtype(qual_tpe, dynamic) {
            return Ok(qual);
        }
        let converted = self.converted(qual, Goal::Conform(selectable), ctx)?;
        converted.ok_or(Refusal::gap("structural selection without reflectiveSelectable"))
    }

    /// Whether `t` widens to a value class or a by-name one.
    pub fn is_value_class_type(&mut self, t: TypeId) -> bool {
        let widened = self.u.widen(t);
        let value = self.u.by_name(widened).unwrap_or(widened);
        self.u.value_class(value).is_some()
    }

    /// `call.$asInstanceOf$[tpe]`, or `call` if it is an error; a value of value class type
    /// `tpe` boxed first if `qual`, before any conversion to a `Selectable`, is a
    /// `reflect.Selectable` (dotty's `maybeBoxingCast`).
    pub fn structural_cast(
        &mut self,
        at: Span,
        (qual, call): (TNodeId, TNodeId),
        tpe: TypeId,
        ctx: Ctx,
    ) -> TNodeId {
        if self.is_error(call) {
            return call;
        }
        let reflective = self.u.class_ref("scala.reflect.Selectable");
        let qual_tpe = self.zonk(self.tpd.tpe(qual));
        let boxed = if self.is_value_class_type(tpe) && self.u.is_subtype(qual_tpe, reflective) {
            match self.structural_box(call, tpe, ctx) {
                Ok(boxed) => boxed,
                Err(what) => return self.unsupported_tree(at, what),
            }
        } else {
            call
        };
        self.cast_to_captured(boxed, tpe).unwrap_or_else(|what| self.unsupported_tree(at, what))
    }

    /// Completes the abstract type or type parameter the widened type of `pre` refers to, and the
    /// one its upper bound refers to in turn: `T` and `U` of `t: T` with `T <: U`.
    fn complete_bounds(&mut self, pre: TypeId) {
        let mut bound = self.u.widen(pre);
        for _ in 0..tasty::MAX_STEPS {
            bound = self.u.dealias(bound);
            let Some(sym) = self.u.sym_of(bound).filter(|&s| self.u.is_type_symbol(s) && !self.u.is_class(s))
            else {
                return;
            };
            self.complete(sym);
            let Some(hi) = self.u.abstract_upper(bound) else { return };
            bound = hi;
        }
    }

    /// `new V(call.$asInstanceOf$[U])` for value class type `tpe`, `V`, of underlying type `U`.
    fn structural_box(&mut self, call: TNodeId, tpe: TypeId, ctx: Ctx) -> Result<TNodeId, Refusal> {
        let widened = self.u.widen(tpe);
        let value = self.u.by_name(widened).unwrap_or(widened);
        let value = self.u.dealias(value);
        let class = self
            .u
            .value_class(value)
            .ok_or(Refusal::gap("structural member of an intersected value class"))?;
        let field =
            self.u.underlying(class).ok_or(Refusal::gap("value class without an underlying value"))?;
        let underlying = self.u.member_info(value, field);
        let underlying = self.final_result(underlying);
        let unboxed = self.cast_to_captured(call, underlying)?;
        let span = self.tpd.span(call);
        let start = span.start_pos().to_synthetic();
        let class_ref = crate::defn::type_ref(self.u, class);
        let tpt = self.type_tree(class_ref, start, false);
        let new = self.tpd.node(T::New { tpt }, start, Some(class_ref), None);
        let new = self.spliced(new);
        let init = TName { name: self.name(nme::CONSTRUCTOR), is_type: false };
        let mut fun = self.ast.node(Tree::Select { qualifier: new, name: init });
        self.ast.with_span(fun, start);
        if let Some(targs) = self.u.applied(value).map(|(_, targs)| targs.to_vec()) {
            let targs: Vec<NodeId> = targs
                .into_iter()
                .map(|a| {
                    let tree = self.type_tree(a, start, false);
                    self.spliced(tree)
                })
                .collect();
            let args = self.ast.list(&targs);
            fun = self.ast.node(Tree::TypeApply { fun, args });
            self.ast.with_span(fun, start);
        }
        let arg = self.spliced(unboxed);
        let args = self.ast.list(&[arg]);
        let apply = self.ast.node(Tree::Apply { fun, args });
        self.ast.with_span(apply, span);
        Ok(self.typed(apply, Pt::Any, ctx))
    }
}
