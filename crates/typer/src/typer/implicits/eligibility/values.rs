// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Whether an implicit may give a value of a type (dotty's `valueTypeCandidateKind`).

use super::super::super::Typer;
use super::super::super::overloads::refers_to_params;
use super::super::as_good::may_conform;
use super::super::candidates::Candidate;
use super::super::function_goals::implicit_value_type;
use super::super::memos::cannot_fit_memoized;
use super::reference_type;
use tasty::{SymbolId, Type, TypeId, Universe};

/// Tells whether candidate `c` gives a value that may conform to `pt`; one with explicit
/// parameters gives none unless `pt` is a function type. Context function types are compared by
/// their results (dotty's `normalize`).
pub fn gives_value(t: &mut Typer<'_>, c: Candidate, pt: TypeId) -> bool {
    complete_result(t, c, pt);
    if cannot_fit_memoized(t, c.sym, pt) {
        return false;
    }
    t.unconstrained(|t| {
        let tpe = reference_type(t, c);
        let tpe = without_implicit_clauses(t.u, tpe, c.sym);
        let tpe = t.poly_instance(tpe, c.sym, false);
        let Some(value) = implicit_value_type(t, tpe, c.sym, pt) else { return false };
        let widened = t.u.widen(value);
        let result = t.context_result(widened);
        let value = if result == widened { value } else { result };
        let pt = t.context_result(pt);
        let pt = t.types().wild_approx(pt);
        may_conform(&mut t.types(), value, pt)
    })
}

/// Drops the implicit clauses that follow the type parameters of `tpe`, the type of method `meth`,
/// if what is left refers to none of their parameters and is a type without wildcards, so that
/// instantiating it instantiates no clause that is stripped then.
fn without_implicit_clauses(u: &mut Universe, tpe: TypeId, meth: SymbolId) -> TypeId {
    let Type::Poly { binder, params, result } = *u.ty(tpe) else { return tpe };
    let mut rest = result;
    while let Type::Method { binder, result, implicit: true, .. } = *u.ty(rest) {
        if refers_to_params(u, result, binder, meth) {
            return tpe;
        }
        rest = result;
    }
    let kept = matches!(u.ty(rest), Type::Method { .. } | Type::Poly { .. })
        || u.any_mapped_part(rest, &mut |u, x| matches!(u.ty(x), Type::Wildcard(_)));
    if kept || rest == result { tpe } else { u.intern_type(Type::Poly { binder, params, result: rest }) }
}

/// Completes the class of the result type of candidate `c` and the members `pt` refines.
fn complete_result(t: &mut Typer<'_>, c: Candidate, pt: TypeId) {
    let info = t.u.info(c.sym);
    let result = t.types().final_result(info);
    if let Some(class) = t.u.class_symbol(result) {
        t.complete(class);
    }
    t.complete_refined_members(result, pt);
}
