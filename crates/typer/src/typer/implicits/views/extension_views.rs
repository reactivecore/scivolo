// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Implicit values, and the objects and values of an implicit scope, as containers of extension
//! methods (dotty's `Candidate.Extension`): `qual.name` typed as `c.name(qual)`.

use super::super::super::{Pt, Refusal, Typer};
use super::super::candidates::{Candidate, candidate_ref};
use super::super::failed_inlines::expanded_after_typer;
use super::super::misfits::{NOT_FOUND, NOT_IMPLICIT, OTHER_TYPE};
use super::super::search::AMBIGUOUS;
use super::fallback::receiver_type;
use super::view_kinds::{extension_members, offers_extension};
use super::{Goal, ViewSearch};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use crate::typer::dependent_params::mentions_params;
use syntax::ast::{NodeId, TName, Tree};
use tasty::{Binder, Binding, SymbolId, Type, TypeId};

/// The refusal of an implicit method whose result would hold the extension method.
const METHOD_EXTENSION: Refusal = Refusal::gap("extension method of an implicit method");
/// The refusal of an implicit method whose ambiguous implicit arguments the arguments of the
/// extension call may decide (dotty's `deepenProtoTrans` in `implicitArgs`).
const UNDEEPENED: Refusal = Refusal::gap("ambiguous implicit argument of an extension container");

impl Typer<'_> {
    /// Types selection `id` of `name` from `qual` as `c.name(qual)`, the extension method of
    /// implicit value `c` a view search found, as `"ab".twice` becomes `ops.twice("ab")`. An
    /// expected value type does not take part in typing the call of one method, which is adapted
    /// to it after; it chooses among overloaded ones, as `val s: String = q.g` among `g: Int` and
    /// `g: String`.
    pub fn implicit_extension_select(
        &mut self,
        id: NodeId,
        qual: TNodeId,
        c: Candidate,
        name: TName,
        pt: Pt,
        ctx: Ctx,
    ) -> TNodeId {
        let text = self.text(name.name).to_owned();
        let container = match ViewSearch::new(qual, Goal::Member(&text), ctx).container(self, c, &text) {
            Ok(t) => t,
            Err(r) => return self.unsupported(id, r),
        };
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
    /// Gives the container of the extension method `name` of implicit value `c` for the tree as
    /// receiver: a reference to `c`, an implicit method applied as for `try_extension`.
    fn container(&self, t: &mut Typer<'_>, c: Candidate, name: &str) -> Result<TNodeId, Refusal> {
        let at = t.tpd.span(self.tree).start_pos();
        let tpe = t.ref_type(c.prefix, c.sym);
        let info = t.method_info(tpe).unwrap_or(tpe);
        match *t.u.ty(info) {
            Type::Method { .. } | Type::Poly { .. } => self.conditional_container(t, c, name),
            _ => {
                let container = candidate_ref(t, c, at, self.ctx)?;
                self.expanded_container(t, container)
            }
        }
    }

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
            for m in methods {
                let (fits, clean, _) = t.speculatively(|t| self.receiver_fits(t, (c, name), container, m));
                if clean && fits.is_ok() {
                    return self.expanded_container(t, container);
                }
            }
            return Err(OTHER_TYPE);
        }
        let [method] = methods[..] else { return Err(OTHER_TYPE) };
        self.receiver_fits(t, (c, name), container, method)?;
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
            Ok::<bool, Refusal>(t.conforms(from, receiver))
        };
        for method in extension_members(t, value, name)? {
            let (fit, clean, _) = t.speculatively(|t| fits(t, method));
            if clean && fit? {
                self.check_seen(t, c, name)?;
                fits(t, method)?;
                return match t.with_implicit_args(container, (at, at), self.ctx, 1) {
                    Err(AMBIGUOUS) if matches!(self.goal, Goal::Call(..)) => Err(UNDEEPENED),
                    found => self.expanded_container(t, found?),
                };
            }
        }
        Err(OTHER_TYPE)
    }

    /// Checks that extension method `method`, named `name`, of implicit value `container`, a reference
    /// to candidate `c`, takes the tree as its receiver; `Err` says why not.
    fn receiver_fits(
        &self,
        t: &mut Typer<'_>,
        (c, name): (Candidate, &str),
        container: TNodeId,
        method: SymbolId,
    ) -> Result<(), Refusal> {
        let at = t.tpd.span(self.tree).start_pos();
        let select = t.build().select(container, method, at);
        let mut select = t.with_type_vars(select)?;
        let mut info = t.method_info(t.tpd.tpe(select)).unwrap_or(t.tpd.tpe(select));
        if t.u.poly(info).is_some() {
            select = t.with_type_vars(select)?;
            info = t.method_info(t.tpd.tpe(select)).unwrap_or(t.tpd.tpe(select));
        }
        let Some(Binding { params, implicit: false, binder, result, .. }) = t.u.method(info) else {
            return Err(Refusal::gap("extension method with a using clause before its receiver"));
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
        if t.unconstrained(|t| t.conforms(from, receiver)) {
            self.check_seen(t, c, name)?;
            t.conforms(from, receiver);
            return self.using_args_exist(t, (binder, result), method);
        }
        if t.constant_of(self.tree).is_some() && t.types().widens_to(from, receiver) {
            return Err(Refusal::gap("extension method of an implicit value on a widened constant"));
        }
        Err(OTHER_TYPE)
    }

    /// Checks that implicit arguments exist for the using clause `result` after the receiver
    /// clause of binder `binder` of extension method `method`, as `(using Has[F])` of `shown` in
    /// `given Ops[List]`; a parameter whose type mentions a parameter of `method` or is not fully
    /// defined is not checked.
    fn using_args_exist(
        &self,
        t: &mut Typer<'_>,
        (binder, result): (Binder, TypeId),
        method: SymbolId,
    ) -> Result<(), Refusal> {
        let Some(clause) = t.u.method(result).filter(|m| m.implicit) else { return Ok(()) };
        let (inner, formals) = (clause.binder, clause.param_types());
        let at = t.tpd.span(self.tree).start_pos();
        for formal in formals {
            let dependent =
                [binder, inner].into_iter().any(|b| mentions_params(t.u, formal, b, Some(method)));
            let checked = !dependent && t.types().is_fully_defined(formal);
            if checked && !t.implicit_exists(formal, at, self.ctx, 1)? {
                return Err(NOT_FOUND);
            }
        }
        Ok(())
    }
}
