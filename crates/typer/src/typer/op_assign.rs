// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/NameOps.scala
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/EtaExpansion.scala
//! Assignment operators `x op= y` typed as `x = x op y` when `x` has no member `op=` that takes `y`
//! (dotty's `typedOpAssign`).

use super::implicits::Goal;
use super::lift::LIFTING;
use super::state::TyperMark;
use super::{Pt, Refusal, Typer};
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tree as T};
use names::nme;
use syntax::ast::{List, NodeId, Span, TName, Tree};
use tasty::TypeId;

/// Whether `name` is an assignment operator such as `+=` (dotty's `isOpAssignmentName`).
fn is_op_assignment_name(name: &str) -> bool {
    let Some(first) = name.chars().next() else { return false };
    !matches!(name, nme::NE | nme::LE | nme::GE)
        && name.ends_with('=')
        && first != '='
        && syntax::scan::chars::is_operator_part(first)
}

/// The operator of assignment operator `name`: `+` for `+=`.
fn op_text(name: &str) -> &str {
    &name[..name.len() - 1]
}

impl Typer<'_> {
    /// `lhs = lhs op args`, or `q.update[Ts](as, q.apply[Ts](as) op args)` for `lhs`
    /// `q.apply[Ts](as)`, the type arguments if any, for application `id` of `lhs.op=`, the parts of
    /// `lhs` already lifted (dotty's `typedOpAssign`, then `typedAssign`).
    fn lifted_op_assign(&mut self, id: NodeId, lhs: TNodeId, op: &str, args: List, ctx: Ctx) -> TNodeId {
        let span = self.ast.span(id);
        let lhs_span = self.tpd.span(lhs);
        let copy = self.copied_path(lhs);
        let qualifier = self.spliced(copy);
        let op = TName { name: self.name(op), is_type: false };
        let select = self.ast.node(Tree::Select { qualifier, name: op });
        self.ast.with_span(select, Span::synthetic(lhs_span.start(), lhs_span.end()));
        let last = *self.ast.items(args).last().expect("an argument");
        let rhs = self.ast.node(Tree::Apply { fun: select, args });
        let span = Span::synthetic(span.start(), self.ast.written_span(last).end());
        self.ast.with_span(rhs, span);
        let T::Apply { fun, args: lhs_args } = *self.tpd.tree(lhs) else {
            let target = self.spliced(lhs);
            let assign = self.ast.node(Tree::Assign { lhs: target, rhs });
            self.ast.with_span(assign, span);
            return self.typed_assign(assign, (target, rhs), Pt::Any, ctx);
        };
        let (apply, targs) = match *self.tpd.tree(fun) {
            T::TypeApply { fun, args } => (fun, Some(args)),
            _ => (fun, None),
        };
        let receiver = match *self.tpd.tree(apply) {
            T::Select { qualifier, name } if self.text(name.name) == nme::APPLY => qualifier,
            _ => return self.unsupported(id, "assignment operator on a call other than apply"),
        };
        let receiver = self.spliced(receiver);
        let name = TName { name: self.name(nme::UPDATE), is_type: false };
        let mut update = self.ast.node(Tree::Select { qualifier: receiver, name });
        let receiver_span = self.ast.span(receiver);
        self.ast.with_span(update, Span::synthetic(receiver_span.start(), receiver_span.end()));
        if let Some(targs) = targs {
            let targs: Vec<NodeId> =
                self.tpd.items(targs).to_vec().into_iter().map(|a| self.spliced(a)).collect();
            let envelope = targs.iter().fold(self.ast.span(update), |s, &a| s.union(self.ast.span(a)));
            let args = self.ast.list(&targs);
            let applied = self.ast.node(Tree::TypeApply { fun: update, args });
            self.ast.with_span(applied, Span::synthetic(envelope.start(), envelope.end()));
            update = applied;
        }
        let mut items: Vec<NodeId> =
            self.tpd.items(lhs_args).to_vec().into_iter().map(|a| self.spliced(a)).collect();
        items.push(rhs);
        let update_args = self.ast.list(&items);
        let call = self.ast.node(Tree::Apply { fun: update, args: update_args });
        self.ast.with_span(call, span);
        self.typed_apply(call, update, update_args, Pt::Any, ctx)
    }

    /// Types application `id` of `fun`, `lhs.op=`, to `args` as `lhs = lhs op args` where `lhs` has
    /// no member `op=`, or one the call of which has errors that the assignment has not; `None` if
    /// `fun` is no assignment operator, or `lhs` cannot be assigned as it is the cast value of a
    /// structural member or a type application.
    pub fn op_assign(&mut self, id: NodeId, fun: NodeId, args: List, pt: Pt, ctx: Ctx) -> Option<TNodeId> {
        let Tree::Select { qualifier: lhs, name } = *self.ast.tree(fun) else { return None };
        let text = self.text(name.name).to_owned();
        if name.is_type || !is_op_assignment_name(&text) || self.ast.items(args).is_empty() {
            return None;
        }
        let (reports, errors) = (self.reports, self.diags.error_count());
        let typed_lhs = self.typed(lhs, Pt::Any, ctx);
        let clean = self.reports == reports && self.diags.error_count() == errors;
        let has_member = if clean { self.has_member(typed_lhs, &text, ctx) } else { Ok(true) };
        let assigned = !matches!(self.tpd.tree(typed_lhs), T::TypeApply { .. });
        match has_member {
            Ok(false) if assigned => Some(self.assigned_by_op(id, typed_lhs, &text, args, ctx)),
            Err(what) => Some(self.unsupported(id, what)),
            Ok(has_member) => {
                self.typed_ahead(lhs, typed_lhs, ctx);
                if !(has_member && clean && assigned) {
                    return None;
                }
                let entered = self.syms.entered();
                let before = TyperMark::trial(self);
                let call = self.typed_member_apply(id, fun, args, pt, ctx);
                if before.reports.refused(self) || !before.reports.failed(self) {
                    before.commit();
                    return Some(call);
                }
                let called = before.park(self);
                let trees = self.ast.items(args).to_vec();
                self.forget_definitions_since(&trees, entered);
                let before = TyperMark::trial(self);
                let assign = self.assigned_by_op(id, typed_lhs, &text, args, ctx);
                if before.reports.refused(self) || before.reports.failed(self) {
                    before.abandon(self);
                    called.resume(self);
                    return Some(call);
                }
                before.commit();
                Some(assign)
            }
        }
    }

    /// Types `lhs = lhs op args` for application `id` of assignment operator `name` of `typed_lhs`.
    fn assigned_by_op(
        &mut self,
        id: NodeId,
        typed_lhs: TNodeId,
        name: &str,
        args: List,
        ctx: Ctx,
    ) -> TNodeId {
        let mut defs = Vec::new();
        let lifted = match self.lift_assigned(&mut defs, typed_lhs, ctx) {
            Ok(lifted) => lifted,
            Err(what) => return self.unsupported(id, what),
        };
        let assign = self.lifted_op_assign(id, lifted, op_text(name), args, ctx);
        self.wrap_defs(defs, assign)
    }

    /// Assignment target `lhs` with the prefix of its selection and the arguments of its call
    /// lifted (dotty's `liftAssigned` with `LiftComplex`).
    fn lift_assigned(&mut self, defs: &mut Vec<TNodeId>, lhs: TNodeId, ctx: Ctx) -> Result<TNodeId, Refusal> {
        let span = self.tpd.span(lhs);
        let (tpe, sym) = (self.tpd.get(lhs).tpe, self.tpd.sym(lhs));
        match *self.tpd.tree(lhs) {
            T::Select { qualifier, name } => {
                let lifted = self.lift(defs, qualifier, "", true, ctx);
                if lifted == qualifier {
                    return Ok(lhs);
                }
                let sym = sym.ok_or(LIFTING)?;
                let site = self.tpd.tpe(lifted);
                let tpe = self.ref_type(Some(site), sym);
                Ok(self.tpd.node(T::Select { qualifier: lifted, name }, span, Some(tpe), Some(sym)))
            }
            T::Apply { fun, args } => {
                let fun_tpe = self.tpd.tpe(fun);
                let info = self.method_info(fun_tpe).unwrap_or(fun_tpe);
                let Some(params) = self.u.method(info).map(|m| m.params.to_vec()) else {
                    return Err(LIFTING);
                };
                let items = self.tpd.items(args).to_vec();
                if items.len() != params.len() {
                    return Err(Refusal::gap("assignment operator on a call with repeated arguments"));
                }
                let fun = match *self.tpd.tree(fun) {
                    T::TypeApply { fun: select, args: targs } => {
                        let select = self.lift_assigned(defs, select, ctx)?;
                        let types: Vec<TypeId> =
                            self.tpd.items(targs).iter().map(|&a| self.tpd.tpe(a)).collect();
                        let tpe = self.instantiated(select, &types)?;
                        self.tpd.node(
                            T::TypeApply { fun: select, args: targs },
                            self.tpd.span(fun),
                            Some(tpe),
                            None,
                        )
                    }
                    T::Select { .. } => self.lift_assigned(defs, fun, ctx)?,
                    _ => return Err(Refusal::gap("assignment operator on a complex call")),
                };
                let mut arg_defs = Vec::new();
                let lifted = self.lift_args(&mut arg_defs, &params, &items, true, ctx);
                defs.extend(arg_defs.into_iter().map(|(_, d)| d));
                let args = self.tpd.list(&lifted);
                Ok(self.tpd.node(T::Apply { fun, args }, span, tpe, sym))
            }
            _ => Ok(lhs),
        }
    }

    /// Tells whether the type of `qual`, or the type the enclosing cases give it, has a term member
    /// `name`, possibly after an implicit conversion.
    fn has_member(&mut self, qual: TNodeId, name: &str, ctx: Ctx) -> Result<bool, Refusal> {
        if self.has_typed_member(qual, name, ctx)? {
            return Ok(true);
        }
        self.gadt_healed(qual).map_or(Ok(false), |healed| self.has_typed_member(healed, name, ctx))
    }

    /// Tells whether the type of `qual` has a term member `name`, possibly after an implicit
    /// conversion.
    fn has_typed_member(&mut self, qual: TNodeId, name: &str, ctx: Ctx) -> Result<bool, Refusal> {
        let tpe = self.tpd.tpe(qual);
        let tpe = self.widen_if_unstable(tpe);
        let members = self.type_members(tpe, name);
        if members.iter().any(|&s| !self.u.is_type_symbol(s)) || self.derives_dynamic(qual) {
            return Ok(true);
        }
        if self.extension_visible(name, ctx) {
            if !self.extensions_reject(qual, name, Pt::Any, ctx)
                || self.implicit_member_found(qual, name, ctx)
            {
                return Ok(true);
            }
            return Err(Refusal::gap("extension method"));
        }
        Ok(self.unconstrained(|t| t.converted(qual, Goal::Member(name), ctx))?.is_some())
    }
}
