// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Dynamic.scala
//! Structural refinements `{ val a: T; def m(x: A): R }` and selections of their members
//! (dotty's `handleStructural`).

use super::implicits::Goal;
use super::{Pt, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{NodeId, Span, TName, Tree};
use tasty::{Type, TypeId};

impl Typer<'_> {
    /// Selection `id` of member `name` of `qual`, which only a term refinement of its type `pre`
    /// declares, `qual` made a `Selectable`: a method left for `structural_call`, a value
    /// `qual.selectDynamic("name").$asInstanceOf$[T]`, as `pt` expects; an error if several
    /// refinements declare it with different parameters; `None` if none does.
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
        let (info, in_bound) = match self.u.term_refinement_named(pre, n) {
            Some(info) => (info, false),
            None => {
                let widened = self.u.widen(pre);
                let hi = self.upper_bound(widened)?;
                let info = self.u.term_refinement_named(hi, n)?;
                if self.mentions_this(hi) {
                    return Some(
                        self.unsupported(id, "structural member of a bound referring to a path or itself"),
                    );
                }
                if !matches!(self.u.ty(info), Type::Method { .. }) && self.u.by_name(info).is_none() {
                    return Some(self.unsupported(id, "structural value of a type parameter's bound"));
                }
                (info, true)
            }
        };
        let mut recursive = false;
        self.u.map_type(info, &mut |_, part| {
            recursive |= part == pre;
            None
        });
        if recursive && matches!(self.u.ty(pre), Type::TermRef(..)) && self.u.resolve_ref(pre).is_none() {
            return Some(self.unsupported(id, "structural member referring to a structural prefix"));
        }
        let method = match *self.u.ty(info) {
            Type::Poly { .. } => return Some(self.unsupported(id, "polymorphic structural method")),
            Type::Method { .. } => true,
            _ => false,
        };
        let tpe = match in_bound {
            true => self.u.by_name(info).unwrap_or(info),
            false => self.u.intern_type(Type::TermRef(pre, n)),
        };
        let span = self.ast.span(id);
        if method {
            return Some(self.structural_method(qual, name, info, span));
        }
        let qual = match self.selectable_qual(qual, ctx) {
            Ok(q) => q,
            Err(what) => return Some(self.unsupported(id, what)),
        };
        let (fun, literal) = self.structural_fun(qual, nme::SELECT_DYNAMIC, &text, span);
        let (apply, _) = self.applied(fun, &[literal]);
        let call = self.typed(apply, Pt::Any, ctx);
        Some(self.structural_cast(span, (qual, call), tpe, ctx))
    }

    /// `qual`, converted to a `Selectable` if it is neither a `Selectable` nor a `Dynamic`.
    pub fn selectable_qual(&mut self, qual: TNodeId, ctx: Ctx) -> Result<TNodeId, &'static str> {
        let selectable = self.u.class_ref(crate::defn::SELECTABLE);
        let dynamic = self.u.class_ref(crate::defn::DYNAMIC);
        let qual_tpe = self.zonk(self.tpd.tpe(qual));
        if self.u.is_subtype(qual_tpe, selectable) || self.u.is_subtype(qual_tpe, dynamic) {
            return Ok(qual);
        }
        let converted = self.converted(qual, Goal::Conform(selectable), ctx)?;
        converted.ok_or("structural selection without reflectiveSelectable")
    }

    /// Whether `t` widens to a value class or a by-name one.
    pub fn is_value_class_type(&mut self, t: TypeId) -> bool {
        let widened = self.u.widen(t);
        let value = self.u.by_name(widened).unwrap_or(widened);
        self.u.value_class(value).is_some()
    }

    /// `call.$asInstanceOf$[tpe]`, or `call` if it is an error; a value of value class type
    /// `tpe` read through a `reflect.Selectable` `qual` boxed first (dotty's `maybeBoxingCast`).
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

    /// Tells whether `t` mentions a `this` or the `this` of a recursive type, as a path-dependent
    /// bound `AnyRef { def get: C.this.T }` or a refinement whose members refer to one another.
    fn mentions_this(&mut self, t: TypeId) -> bool {
        let mut found = false;
        self.u.map_type(t, &mut |u, part| {
            found |= matches!(u.ty(part), Type::This(_) | Type::RecThis(_));
            None
        });
        found
    }

    /// The upper bound of `t` if it refers to an abstract type or a type parameter, as
    /// `AnyRef { def isDefined(): Boolean }` of `T <: AnyRef { def isDefined(): Boolean }`.
    fn upper_bound(&mut self, t: TypeId) -> Option<TypeId> {
        let sym = self.u.sym_of(t).filter(|&s| self.u.is_type_symbol(s) && !self.u.is_class(s))?;
        self.complete(sym);
        let info = self.u.info(sym);
        self.u.bounds(info).map(|(_, hi)| hi)
    }

    /// `new V(call.$asInstanceOf$[U])` for value class type `tpe`, `V`, of underlying type `U`.
    fn structural_box(&mut self, call: TNodeId, tpe: TypeId, ctx: Ctx) -> Result<TNodeId, &'static str> {
        let widened = self.u.widen(tpe);
        let value = self.u.by_name(widened).unwrap_or(widened);
        let value = self.u.dealias(value);
        let class = self.u.value_class(value).ok_or("structural member of an intersected value class")?;
        let field = self.u.underlying(class).ok_or("value class without an underlying value")?;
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
