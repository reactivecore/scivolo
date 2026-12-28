// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! The messages of searches whose candidates failed their inline expansion.

use super::super::super::Typer;
use super::found_args::FailedTree;
use super::found_candidate::static_path;
use super::laid_text::{Text, joined, tree};
use super::missing_given::candidate_shown;
use super::not_found::summoned_not_found_text;
use crate::ctx::Ctx;
use tasty::{SymbolId, TypeId, TypeVars};

/// Determines dotty's text for `summonInline[formal]` in `ctx` whose candidates all failed
/// their inline expansion, as `inline given firstD: TD[Int] = error("...")`: `No given instance
/// ... was found` with an `I found:` note of the failure dotty keeps, the first found of those
/// with the largest tree (`rfailures.reverse.maxBy(_.tree.treeSize)` in `Implicits.rank`), named
/// by its path and reported as not matching `formal`. `None` unless each implicit that may
/// supply `formal` is such a candidate, all given values (no type or term parameters) selected
/// from one prefix, several only if each body is a `compiletime.error` of a literal of one size,
/// so all of one tree size, the first a member of an object, and `formal` has no
/// `implicitNotFound` message.
pub fn summoned_expansion_failure_text(t: &mut Typer<'_>, formal: TypeId, ctx: Ctx) -> Option<String> {
    let failed = t.history.failed_inlines.expanded().to_vec();
    if failed.is_empty() || !t.derives_nothing(ctx) || !t.is_fully_defined(formal) {
        return None;
    }
    let suppliers = t.suppliers_of(formal, ctx)?;
    let supplies = |m| suppliers.found.iter().any(|&(s, _)| s == m);
    let only_failed = suppliers.found.iter().all(|&(s, _)| failed.iter().any(|f| f.method == s))
        && failed.iter().all(|f| supplies(f.method));
    if !only_failed || suppliers.convertible || suppliers.suggested || !suppliers.bounded.is_empty() {
        return None;
    }

    let first = failed[0];
    let same_trees = failed.iter().all(|f| {
        let info = t.u.info(f.method);
        f.prefix.is_some()
            && f.prefix == first.prefix
            && (failed.len() == 1 || f.error_body.is_some() && f.error_body == first.error_body)
            && t.u.method(info).is_none()
            && t.u.poly(info).is_none()
    });
    if !same_trees {
        return None;
    }
    let s = first.method;
    let path = static_path(t, s)?;

    let headline = summoned_not_found_text(t, formal)?;
    if !headline.starts_with("No given instance of type ") {
        return None;
    }
    let (candidate, shown) = (candidate_shown(t, s)?, t.message_text(formal)?);
    Some(format!("{headline}.\nI found:\n\n    {path}\n\nBut {candidate} does not match type {shown}."))
}

/// Makes the tree dotty shows for candidate `s`, shown as `path`, whose inline expansion for
/// `formal` failed in the search: `NoInt.derived[Int]`, with that `s` does not match `formal` as
/// the reason (`MismatchedImplicit`); `None` for a candidate that did not fail so or takes
/// parameters.
pub fn unexpanded_candidate(
    t: &mut Typer<'_>,
    path: &str,
    (s, formal): (SymbolId, TypeId),
) -> Option<FailedTree> {
    let failed = &t.history.failed_inlines;
    if !failed.has_failed(s, |_| true) {
        return None;
    }
    let mark = t.constraint.mark();
    let targs = result_targs(t, s, formal);
    t.constraint.rollback(mark);
    let targs = targs?.into_iter().map(|a| t.given_text(a)).collect::<Option<Vec<_>>>()?;

    let (candidate, shown) = (candidate_shown(t, s)?, t.given_text(formal)?);
    let reason = format!("{candidate} does not match type {shown}");
    if targs.is_empty() {
        return Some(FailedTree { text: path.into(), reason, size: 2 });
    }
    let size = 3 + targs.len();
    let targs: Vec<Text> = targs.iter().map(|a| a.as_str().into()).collect();
    let text = tree(vec![path.into(), "[".into(), joined(targs, ", "), "]".into()]);
    Some(FailedTree { text, reason, size })
}

/// Finds the type arguments, none for a monomorphic one, for which implicit value `s` without
/// parameters conforms to `formal`; the constraint keeps them.
fn result_targs(t: &mut Typer<'_>, s: SymbolId, formal: TypeId) -> Option<Vec<TypeId>> {
    let info = t.u.info(s);
    let (vars, result) = match t.u.poly(info).map(|p| (p.binder, p.params.to_vec(), p.result)) {
        Some((binder, params, result)) => {
            let names: Vec<_> = params.iter().map(|&(n, _)| n).collect();
            let vars: Vec<TypeId> = names.iter().map(|_| t.constraint.fresh(t.u)).collect();
            (vars.clone(), t.instantiate_poly(result, binder, &names, &vars, Some(s)))
        }
        None => (Vec::new(), info),
    };
    if t.u.method(result).is_some() {
        return None;
    }
    let result = t.u.by_name(result).unwrap_or(result);
    if !t.conforms(result, formal) {
        return None;
    }
    let targs: Vec<TypeId> = vars.into_iter().map(|v| t.zonk(v)).collect();
    targs.iter().all(|&a| t.is_fully_defined(a)).then_some(targs)
}
