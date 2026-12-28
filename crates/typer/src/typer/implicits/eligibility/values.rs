// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Whether an implicit may give a value of a type (dotty's `valueTypeCandidateKind`).

use super::super::super::Typer;
use super::super::as_good::may_conform;
use super::super::candidates::Candidate;
use super::super::function_goals::implicit_value_type;
use super::super::memos::cannot_fit_memoized;
use super::reference_type;
use tasty::TypeId;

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

/// Completes the class of the result type of candidate `c` and the members `pt` refines.
fn complete_result(t: &mut Typer<'_>, c: Candidate, pt: TypeId) {
    let info = t.u.info(c.sym);
    let result = t.types().final_result(info);
    if let Some(class) = t.u.class_symbol(result) {
        t.complete(class);
    }
    t.complete_refined_members(result, pt);
}
