// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Typing a candidate as an implicit argument (dotty's `typedImplicit`), and implicit methods as
//! values of a function type (dotty's `candidateKind` for a `FunctionN` goal).

use super::super::{Pt, Refusal, Typer};
use super::candidates::{Candidate, macro_candidate_ref};
use super::failed_inlines::expanded_after_typer;
use super::misfits::{OTHER_TYPE, SCALA2_MACRO};
use super::search::{AMBIGUOUS, ImplicitSearch};
use crate::ctx::{Ctx, Mode};
use crate::tpd::TNodeId;
use syntax::diag::Level;
use tasty::{SymbolId, Type, TypeId};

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
    /// Types candidate `c`, an implicit that may fit, as an argument (dotty's `typedImplicit` of a
    /// value): its reference with type variables, adapted to `pt` without conversions while the type
    /// variables of the goal stay open. If `shallow`, gives the reference once its type fits.
    pub fn try_implicit(&self, t: &mut Typer<'_>, c: Candidate, shallow: bool) -> Result<TNodeId, Refusal> {
        let (pt, at, ctx) = (self.pt, self.at, self.ctx);
        let from = t.constraint.count();
        let tree = macro_candidate_ref(t, c, at, ctx)?;
        let tree = t.with_type_vars(tree)?;
        if shallow {
            let tpe = t.tpd.tpe(tree);
            let info = match t.u.sym_of(tpe) {
                Some(s) if t.u.is_type_symbol(s) => tpe,
                _ => t.method_info(tpe).unwrap_or(tpe),
            };
            if !(implicit_fit(t, info, c.sym, pt).is_some() || info != tpe && t.types().conforms(tpe, pt)) {
                return Err(OTHER_TYPE);
            }
            return Ok(tree);
        }
        if t.context_function_parts(pt).is_some() {
            t.check_scala2_macro_candidate(c.sym, SCALA2_MACRO)?;
            return self.contextual_implicit(t, tree);
        }
        let locked = std::mem::replace(&mut t.locked_vars, from);
        let adapted =
            typed_as_implicit(t, |t| t.adapt(tree, Pt::Type(pt), ctx.with_mode(candidate_mode(ctx))));
        t.locked_vars = locked;
        let adapted = adapted?;
        t.check_scala2_macro_candidate(c.sym, SCALA2_MACRO)?;
        let adapted = expanded_after_typer(t, adapted, ctx)?;
        t.link_copied_refs(adapted);
        t.record_implicit_type_quote(adapted, ctx);
        let tpe = t.tpd.tpe(adapted);
        if !t.types().conforms(tpe, pt) {
            return Err(OTHER_TYPE);
        }
        Ok(adapted)
    }

    /// Candidate reference `tree` as an argument of context function type `pt`: a context
    /// closure around it typed with its parameters in scope (dotty's `typedImplicit` of a context
    /// function goal).
    pub fn contextual_implicit(&self, t: &mut Typer<'_>, tree: TNodeId) -> Result<TNodeId, Refusal> {
        let splice = t.ast.node(syntax::ast::Tree::TypeTree);
        t.ast.with_span(splice, t.tpd.span(tree));
        t.splices.insert(splice, tree);
        let ctx = self.ctx.with_mode(candidate_mode(self.ctx));
        let closure = typed_as_implicit(t, |t| t.typed(splice, Pt::Type(self.pt), ctx))?;
        let tpe = t.tpd.tpe(closure);
        if t.types().conforms(tpe, self.pt) { Ok(closure) } else { Err(OTHER_TYPE) }
    }
}

/// Determines the mode a candidate tried in `ctx` is typed in.
fn candidate_mode(ctx: Ctx) -> Mode {
    ctx.mode.with(Mode::NO_VIEWS).with(Mode::CANDIDATE)
}

/// The tree `typing` gives; a misfit if it reports an error or fails by a misfit, `AMBIGUOUS` if by
/// a nested ambiguity.
pub fn typed_as_implicit<'a>(
    t: &mut Typer<'a>,
    typing: impl FnOnce(&mut Typer<'a>) -> TNodeId,
) -> Result<TNodeId, Refusal> {
    let outer = t.unsupported.take();
    let (diags, expansions) = (t.diags.items.len(), t.late.expansions.len());
    let adapted = typing(t);
    let inner = std::mem::replace(&mut t.unsupported, outer);
    if t.diags.items[diags..].iter().any(|d| d.level == Level::Error) {
        t.diags.items.truncate(diags);
        t.late.expansions.truncate(expansions);
        return Err(OTHER_TYPE);
    }
    let Some(inner) = inner else { return Ok(adapted) };
    if let Some(misfit) = super::MISFITS.into_iter().chain([AMBIGUOUS]).find(|&r| inner.is(r)) {
        return Err(misfit);
    }
    t.unsupported.get_or_insert(inner);
    Err(Refusal::gap("implicit method as a function value"))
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
