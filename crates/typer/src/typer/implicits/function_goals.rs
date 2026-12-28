// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Typing a candidate as an implicit argument (dotty's `typedImplicit`), and implicit methods as
//! values of a function type (dotty's `candidateKind` for a `FunctionN` goal).

use super::super::{Pt, Refusal, Typer};
use super::candidates::{Candidate, macro_candidate_ref};
use super::failed_inlines::expanded_after_typer;
use super::misfits::{NOT_IMPLICIT, OTHER_TYPE, SCALA2_MACRO};
use super::search::{AMBIGUOUS, ImplicitSearch};
use crate::tpd::TNodeId;
use syntax::diag::Level;
use tasty::{SymbolId, Type, TypeId};

/// The refusal of a candidate whose result, its references to its implicit parameters made
/// wildcards, fit an expected type with type variables or wildcards, but whose applied result
/// does not: the constraint the wildcards left may differ from dotty's (`AvoidWildcardsMap` in
/// `legalBound`).
const APPROXIMATED_MISFIT: Refusal =
    Refusal::gap("implicit candidate whose result depends on its implicit parameters");

/// Type `tpe` of implicit `sym` as a value compared with `pt`: its implicit clauses stripped,
/// references to their parameters made wildcards, a method as a function type if `pt` is a
/// `FunctionN` type (dotty's `normalize`); `None` if it stays a method.
pub fn implicit_value_type(t: &mut Typer<'_>, tpe: TypeId, sym: SymbolId, pt: TypeId) -> Option<TypeId> {
    let tpe = match *t.u.ty(tpe) {
        Type::Method { binder, params, result, implicit: true, contextual } => {
            let ps = t.u.params_of(params).to_vec();
            let result = t.types().without_false_deps_in(result, (binder, &ps), Some(sym));
            let tpe = t.u.intern_type(Type::Method { binder, params, result, implicit: true, contextual });
            let stripped = t.strip_implicit_clauses(tpe, sym).0;
            wildcard_selections(t.u, stripped)
        }
        _ => tpe,
    };
    let method = t.u.method(tpe).is_some();
    let tpe = match method && t.types().is_function_type(pt) {
        true => t.proto_normalized((tpe, Some(sym)), pt, true, 8)?,
        false => tpe,
    };
    (!matches!(t.u.ty(tpe), Type::Method { .. } | Type::Poly { .. })).then_some(tpe)
}

/// Whether implicit `sym` of type `tpe` fits `pt`: `Some(true)` if its value type conforms,
/// `Some(false)` if it does with context function types replaced by their results (`normalize`),
/// else `Some(true)` if `sym` takes no implicit arguments and it does by
/// `either_defined_further`.
pub fn implicit_fit(t: &mut Typer<'_>, tpe: TypeId, sym: SymbolId, pt: TypeId) -> Option<bool> {
    let value = implicit_value_type(t, tpe, sym, pt)?;
    if t.types().conforms(value, pt) {
        return Some(true);
    }
    let (result, pt_result) = (t.context_result(value), t.context_result(pt));
    if (result != value || pt_result != pt) && t.types().conforms(result, pt_result) {
        return Some(false);
    }
    let method = matches!(t.u.ty(tpe), Type::Method { implicit: true, .. });
    (!method && t.either_defined_further(value, pt)).then_some(true)
}

impl ImplicitSearch {
    /// Candidate `c`, an implicit that may fit, as an argument: referenced, applied to type
    /// variables and to its own implicit arguments, eta-expanded if it is a method and `pt` a
    /// function type. If `shallow`, the reference once its type fits.
    pub fn try_implicit(&self, t: &mut Typer<'_>, c: Candidate, shallow: bool) -> Result<TNodeId, Refusal> {
        let (pt, at, ctx) = (self.pt, self.at, self.ctx);
        let from = t.constraint.count();
        let tree = macro_candidate_ref(t, c, at, ctx)?;
        let tree = t.with_type_vars(tree)?;
        let tpe = t.tpd.tpe(tree);
        let info = match t.u.sym_of(tpe) {
            Some(s) if t.u.is_type_symbol(s) => tpe,
            _ => t.method_info(tpe).unwrap_or(tpe),
        };
        let stripped = t.types().strip_implicit(info);
        let method = t.u.method(stripped).is_some();
        let contextual = t.context_function_parts(pt).is_some();
        let direct = match implicit_fit(t, info, c.sym, pt) {
            None if info != tpe && t.types().conforms(tpe, pt) => true,
            fit => fit.ok_or(OTHER_TYPE)?,
        };
        if shallow {
            return Ok(tree);
        }
        if contextual {
            t.check_scala2_macro_candidate(c.sym, SCALA2_MACRO)?;
            return self.contextual_implicit(t, tree);
        }
        let applied = t.with_implicit_args(tree, (at, at), ctx, self.depth + 1)?;
        t.check_scala2_macro_candidate(c.sym, SCALA2_MACRO)?;
        if applied != tree {
            t.interpolate_zonked(applied, Pt::Type(pt), from)?;
        }
        let tree = match (method, direct) {
            (true, _) => self.eta_expanded_implicit(t, applied)?,
            (false, false) => self.context_applied_implicit(t, applied)?,
            (false, true) => applied,
        };
        let tree = match ctx.after_typer {
            true => tree,
            false => {
                expanded_as_implicit(t, |t| t.inlined_transparent(tree, Pt::Type(pt), ctx).unwrap_or(tree))?
            }
        };
        t.record_inline_call(tree, ctx);
        let tree = expanded_after_typer(t, tree, ctx)?;
        t.link_copied_refs(tree);
        t.record_implicit_type_quote(tree, ctx);
        let tpe = t.tpd.tpe(tree);
        let result = t.method_info(tpe).unwrap_or(tpe);
        if matches!(t.u.ty(result), Type::Method { .. } | Type::Poly { .. }) {
            return Err(NOT_IMPLICIT);
        }
        let lifts = t.u.opaque_lifts();
        if !t.types().conforms(tpe, pt) {
            let value = implicit_value_type(t, info, c.sym, pt);
            let approximated = value.is_some_and(|v| has_wildcard(t.u, v)) && !is_determined(t, pt);
            return Err(if approximated { APPROXIMATED_MISFIT } else { OTHER_TYPE });
        }
        Ok(t.opaque_ascribed(tree, pt, lifts).unwrap_or_else(|| t.gadt_adapted(tree, pt)))
    }

    /// Method reference `tree` eta-expanded to function type `pt`; a misfit if it refers to an
    /// inline implicit method, typing the function reports an error, or fails by a misfit.
    pub fn eta_expanded_implicit(&self, t: &mut Typer<'_>, tree: TNodeId) -> Result<TNodeId, Refusal> {
        if t.is_inline_implicit_ref(tree) {
            return Err(OTHER_TYPE);
        }
        typed_as_implicit(t, |t| t.adapt(tree, Pt::Type(self.pt), self.ctx))
    }

    /// `tree`, a value of a context function type, applied to its implicit arguments for `pt`.
    pub fn context_applied_implicit(&self, t: &mut Typer<'_>, tree: TNodeId) -> Result<TNodeId, Refusal> {
        typed_as_implicit(t, |t| match t.context_function_applied(tree, Pt::Type(self.pt), self.ctx) {
            Some(Ok(applied)) => applied,
            Some(Err(what)) => t.unsupported_tree(t.tpd.span(tree), what),
            None => tree,
        })
    }

    /// Candidate reference `tree` as an argument of context function type `pt`: a context
    /// closure around it typed with its parameters in scope (dotty's `typedImplicit` of a context
    /// function goal).
    pub fn contextual_implicit(&self, t: &mut Typer<'_>, tree: TNodeId) -> Result<TNodeId, Refusal> {
        let splice = t.ast.node(syntax::ast::Tree::TypeTree);
        t.ast.with_span(splice, t.tpd.span(tree));
        t.splices.insert(splice, tree);
        let closure = typed_as_implicit(t, |t| t.typed(splice, Pt::Type(self.pt), self.ctx))?;
        let tpe = t.tpd.tpe(closure);
        if t.types().conforms(tpe, self.pt) { Ok(closure) } else { Err(OTHER_TYPE) }
    }
}

/// The tree `typing` gives; a misfit if it reports an error or fails by a misfit, `AMBIGUOUS` if by
/// a nested ambiguity.
pub fn typed_as_implicit<'a>(
    t: &mut Typer<'a>,
    typing: impl FnOnce(&mut Typer<'a>) -> TNodeId,
) -> Result<TNodeId, Refusal> {
    let (outer, diags) = (t.unsupported.take(), t.diags.items.len());
    let adapted = typing(t);
    let inner = std::mem::replace(&mut t.unsupported, outer);
    if t.diags.items[diags..].iter().any(|d| d.level == Level::Error) {
        t.diags.items.truncate(diags);
        return Err(OTHER_TYPE);
    }
    let Some(inner) = inner else { return Ok(adapted) };
    if let Some(misfit) = super::MISFITS.into_iter().chain([AMBIGUOUS]).find(|&r| inner.is(r)) {
        return Err(misfit);
    }
    t.unsupported.get_or_insert(inner);
    Err(Refusal::gap("implicit method as a function value"))
}

/// The tree `expanding` gives, a transparent inline candidate's expansion; a misfit if it
/// reports an error, such as a macro's `report.errorAndAbort` (dotty's `typedImplicit`).
fn expanded_as_implicit<'a>(
    t: &mut Typer<'a>,
    expanding: impl FnOnce(&mut Typer<'a>) -> TNodeId,
) -> Result<TNodeId, Refusal> {
    let (diags, expansions) = (t.diags.items.len(), t.late.expansions.len());
    let expanded = expanding(t);
    if t.diags.items[diags..].iter().any(|d| d.level == Level::Error) {
        t.diags.items.truncate(diags);
        t.late.expansions.truncate(expansions);
        return Err(OTHER_TYPE);
    }
    Ok(expanded)
}

/// Whether `t` has a wildcard part.
fn has_wildcard(u: &mut tasty::Universe, t: TypeId) -> bool {
    u.any_part(t, &mut |u, x| matches!(u.ty(x), Type::Wildcard(_)))
}

/// Whether comparing with goal `pt` constrains no type variable by a wildcard: `pt` has neither
/// uninstantiated type variables nor wildcards.
fn is_determined(t: &mut Typer<'_>, pt: TypeId) -> bool {
    let pt = t.zonk(pt);
    t.is_fully_defined(pt) && !has_wildcard(t.u, pt)
}

/// `t` with every selection from a wildcard made a wildcard (dotty's `derivedSelect` of a
/// `WildcardType` prefix).
fn wildcard_selections(u: &mut tasty::Universe, t: TypeId) -> TypeId {
    u.map_type(t, &mut |u, x| {
        let (Type::TypeRef(p, _) | Type::TermRef(p, _) | Type::Sym(Some(p), _)) = *u.ty(x) else {
            return None;
        };
        let p = wildcard_selections(u, p);
        matches!(u.ty(p), Type::Wildcard(_)).then(|| u.intern_type(Type::Wildcard(None)))
    })
}
