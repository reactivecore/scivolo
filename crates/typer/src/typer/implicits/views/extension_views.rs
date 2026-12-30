// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Implicit values, and the objects and values of an implicit scope, as containers of extension
//! methods (dotty's `Candidate.Extension`): `qual.name` typed as `c.name(qual)`.

use super::super::super::{Pt, Refusal, Typer};
use super::super::attempts::CANDIDATE_OUTSIDE;
use super::super::candidates::{Candidate, candidate_ref};
use super::super::failed_inlines::expanded_after_typer;
use super::super::misfits::{NOT_FOUND, NOT_IMPLICIT, OTHER_TYPE};
use super::super::search::AMBIGUOUS;
use super::fallback::{receiver_clause, receiver_takes, receiver_type};
use super::ranked::within_selection;
use super::view_kinds::{extension_members, offers_extension};
use super::{Goal, ViewSearch};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use crate::typer::dependent_params::mentions_params;
use syntax::ast::{NodeId, TName, Tree};
use tasty::{Binder, Binding, SymbolId, Type, TypeId, VarId};

/// The refusal of an implicit method whose result would hold the extension method.
const METHOD_EXTENSION: Refusal = Refusal::gap("extension method of an implicit method");
/// The refusal of an implicit method whose ambiguous implicit arguments the arguments of the
/// extension call may decide (dotty's `deepenProtoTrans` in `implicitArgs`).
const UNDEEPENED: Refusal = Refusal::gap("ambiguous implicit argument of an extension container");

impl Typer<'_> {
    /// Types selection `id` of `name` from `qual` as `container.name(qual)`, the extension method of
    /// the container a view search found, as `"ab".twice` becomes `ops.twice("ab")`. An
    /// expected value type does not take part in typing the call of one method, which is adapted
    /// to it after; it chooses among overloaded ones, as `val s: String = q.g` among `g: Int` and
    /// `g: String`.
    pub fn implicit_extension_select(
        &mut self,
        id: NodeId,
        qual: TNodeId,
        container: TNodeId,
        name: TName,
        pt: Pt,
        ctx: Ctx,
    ) -> TNodeId {
        let text = self.text(name.name).to_owned();
        let methods = extension_members(self, self.tpd.tpe(container), &text).unwrap_or_default();
        let qual = self.captured_receiver(qual, &methods);
        let qualifier = self.spliced(container);
        let fun = self.ast.node(Tree::Select { qualifier, name });
        match pt {
            Pt::Type(_) if methods.len() < 2 => {
                let applied = self.ext_method_apply(id, fun, qual, Pt::Any, ctx);
                self.adapt(applied, pt, ctx)
            }
            _ => self.ext_method_apply(id, fun, qual, pt, ctx),
        }
    }
}

impl ViewSearch<'_> {
    /// Gives the reference to candidate `c` if it is a value with one extension method `name`
    /// that takes the tree as its receiver, or with several of which one does; an implicit
    /// method applied to type variables and implicit arguments first (dotty's `hasExtMethod`).
    pub fn fitting_container(&self, t: &mut Typer<'_>, c: Candidate, name: &str) -> Result<TNodeId, Refusal> {
        if !offers_extension(t, c, name)? {
            return Err(NOT_IMPLICIT);
        }
        let tpe = t.ref_type(c.prefix, c.sym);
        let info = t.method_info(tpe).unwrap_or(tpe);
        if matches!(t.u.ty(info), Type::Method { .. } | Type::Poly { .. }) {
            return self.conditional_container(t, c, name);
        }
        let at = t.tpd.span(self.tree).start_pos();
        let container = candidate_ref(t, c, at, self.ctx)?;
        let value = t.tpd.tpe(container);
        let methods = extension_members(t, value, name)?;
        if let [_, _, ..] = methods[..] {
            let mut failure = OTHER_TYPE;
            for m in methods {
                match t.speculatively(|t| self.receiver_fits(t, container, m)) {
                    (Ok(()), true) => return self.expanded_container(t, container),
                    (Err(r), true) if r.is_misfit() => {}
                    (Err(r), true) => failure = r,
                    (_, false) => failure = CANDIDATE_OUTSIDE,
                }
            }
            return Err(failure);
        }
        let [method] = methods[..] else { return Err(OTHER_TYPE) };
        t.speculatively(|t| self.receiver_fits(t, container, method)).0?;
        self.expanded_container(t, container)
    }

    /// Expands container `container` if it is a call of an inline given that dotty's search expands
    /// after the typer.
    fn expanded_container(&self, t: &mut Typer<'_>, container: TNodeId) -> Result<TNodeId, Refusal> {
        t.record_inline_call(container, self.ctx);
        expanded_after_typer(t, container, self.ctx)
    }

    /// Applies implicit method `c` to type variables and to its implicit arguments, if its result
    /// has one extension method `name` whose receiver the tree fits, the receiver constraining the
    /// variables before the arguments are searched (dotty's `typedImplicit` of an extension
    /// candidate).
    fn conditional_container(&self, t: &mut Typer<'_>, c: Candidate, name: &str) -> Result<TNodeId, Refusal> {
        let at = t.tpd.span(self.tree).start_pos();
        let container = candidate_ref(t, c, at, self.ctx)?;
        let container = t.with_type_vars(container)?;
        let tpe = t.tpd.tpe(container);
        let info = t.method_info(tpe).unwrap_or(tpe);
        let value = t.strip_implicit(info);
        if matches!(t.u.ty(value), Type::Method { .. } | Type::Poly { .. }) {
            return Err(METHOD_EXTENSION);
        }
        let by_name =
            t.u.param_clauses(info).iter().flat_map(|(_, ps)| ps.clone()).any(|p| t.u.by_name(p).is_some());
        if by_name {
            return Err(Refusal::gap("extension method of an implicit method with by-name parameters"));
        }
        let from = t.tpd.tpe(self.tree);
        let fits = |t: &mut Typer<'_>, method| {
            let selected = t.ref_type(Some(value), method);
            let method_info = t.method_info(selected).unwrap_or(selected);
            let receiver = receiver_type(t, method, method_info).ok_or(METHOD_EXTENSION)?;
            Ok::<bool, Refusal>(receiver_takes(t, receiver, from))
        };
        for method in extension_members(t, value, name)? {
            let (fit, clean) = t.speculatively(|t| fits(t, method));
            if !clean {
                return Err(CANDIDATE_OUTSIDE);
            }
            if fit? {
                fits(t, method)?;
                return match t.with_implicit_args(container, (at, at), self.ctx, 1) {
                    Err(AMBIGUOUS) if matches!(self.goal, Goal::Call(..)) => Err(UNDEEPENED),
                    found => self.expanded_container(t, found.map_err(within_selection)?),
                };
            }
        }
        Err(OTHER_TYPE)
    }

    /// Checks that extension method `method` of implicit value `container`, applied to the implicit
    /// arguments of the `using` clauses before its receiver, as in `extension (using U)(a: A)`,
    /// takes the tree as its receiver; `Err` says why not (dotty's `tryApplyingExtensionMethod`).
    fn receiver_fits(&self, t: &mut Typer<'_>, container: TNodeId, method: SymbolId) -> Result<(), Refusal> {
        let at = t.tpd.span(self.tree).start_pos();
        let made_from = t.constraint.count();
        let select = t.build().select(container, method, at);
        let mut select = t.with_type_vars(select)?;
        let mut info = t.method_info(t.tpd.tpe(select)).unwrap_or(t.tpd.tpe(select));
        if t.u.poly(info).is_some() {
            select = t.with_type_vars(select)?;
            info = t.method_info(t.tpd.tpe(select)).unwrap_or(t.tpd.tpe(select));
        }
        if t.u.method(info).is_some_and(|m| m.implicit) {
            select = t.with_implicit_args(select, (at, at), self.ctx, 1)?;
            info = t.method_info(t.tpd.tpe(select)).unwrap_or(t.tpd.tpe(select));
        }
        let Some(Binding { params, implicit: false, binder, result, .. }) = t.u.method(info) else {
            return Err(super::VALUE_EXTENSION);
        };
        let [(_, mut receiver)] = params[..] else {
            return Err(super::VALUE_EXTENSION);
        };
        if let Some(r) = t.u.by_name(receiver) {
            receiver = r;
        }
        let from = t.tpd.tpe(self.tree);
        let from = t.zonk(from);
        let from = t.u.normalized(from);
        if receiver_takes(t, receiver, from) {
            let of_receiver =
                t.open_vars(receiver).into_iter().filter(|v| v.0 as usize >= made_from).collect();
            return self.using_args_exist(t, (binder, result), method, of_receiver);
        }
        Err(OTHER_TYPE)
    }

    /// Checks that extension method `name` of `container` may serve call `proto`: what follows a
    /// `using` clause after its receiver, a method as its function, conforms to the type expected of
    /// the call or has the member selected of it, so that no `run(using N)(f: Int => Int): String`
    /// serves `val s: String = a.run(f)` (dotty's `adapt` with a deepened `FunProto`, its
    /// `constrainResult`).
    pub fn call_result_fits(
        &self,
        t: &mut Typer<'_>,
        container: Candidate,
        name: &str,
        proto: usize,
    ) -> bool {
        let value = t.ref_type(container.prefix, container.sym);
        let info = t.method_info(value).unwrap_or(value);
        let stripped = t.strip_implicit(info);
        let value = if stripped == info { value } else { stripped };
        let methods = extension_members(t, value, name).unwrap_or_default();
        let [method] = methods[..] else { return true };
        let (pt, member) = (t.protos[proto].pt, t.protos[proto].member);

        let (fits, clean) = t.speculatively(|t| {
            let selected = t.ref_type(Some(value), method);
            let info = t.method_info(selected).unwrap_or(selected);
            let Some(rest) = receiver_clause(t, method, info).and_then(|c| c.rest) else { return true };
            let rest = if t.u.poly(rest).is_some() { t.poly_instance(rest, method, false) } else { rest };
            if t.u.method(rest).is_none_or(|m| !m.implicit) {
                return true;
            }
            let Some((selected, _)) = member else {
                return t.constrain_applied_result(Some(method), rest, pt).unwrap_or(true);
            };
            let applied = t.strip_implicit(rest);
            let Some(clause) = t.u.method(applied) else { return true };
            let mut parts = clause.param_types();
            parts.push(clause.result);
            let selected = t.text(selected).to_owned();
            let function = t.function_of_kind(parts, false);
            function.is_ok_and(|f| !t.type_members(f, &selected).is_empty())
        });
        fits || !clean
    }

    /// Checks that implicit arguments exist for the using clause `result` after the receiver
    /// clause of binder `binder` of extension method `method`, as `(using Has[F])` of `shown` in
    /// `given Ops[List]`, unless the call passes them or type arguments; a parameter whose type
    /// mentions a value parameter of `method` is not checked, nor may one be missing if `method` has
    /// default arguments. The type variables `of_receiver`, in the receiver's type, are instantiated
    /// first, as `T` of `extension [T](x: Expr[T]) def value(using FromExpr[T])`. One of an open type is ambiguous where several givens fit it, as `N[B]` of `extension (a: A) def run[B](using N[B])(f: Int => B)`.
    fn using_args_exist(
        &self,
        t: &mut Typer<'_>,
        (binder, result): (Binder, TypeId),
        method: SymbolId,
        of_receiver: Vec<VarId>,
    ) -> Result<(), Refusal> {
        let unchecked = match self.goal {
            Goal::Call(_, proto) => t.protos[proto].using,
            Goal::TypeApplied(_) => true,
            _ => false,
        };
        if unchecked {
            return Ok(());
        }
        let result = if t.u.poly(result).is_some() { t.poly_instance(result, method, false) } else { result };
        let Some(clause) = t.u.method(result).filter(|m| m.implicit) else { return Ok(()) };
        let (inner, formals) = (clause.binder, clause.param_types());
        t.instantiate_vars_in(&of_receiver, &formals)?;
        let at = t.tpd.span(self.tree).start_pos();
        for formal in formals {
            let dependent =
                [binder, inner].into_iter().any(|b| mentions_params(t.u, formal, b, Some(method)));
            if dependent {
                continue;
            }
            let defined = t.types().is_fully_defined(formal);
            match t.implicit_exists(formal, at, self.ctx, 1) {
                Ok(false) if !t.has_defaults(method) => return Err(NOT_FOUND),
                Err(r) if defined || r == AMBIGUOUS => return Err(r),
                Ok(_) | Err(_) => {}
            }
        }
        Ok(())
    }
}
