// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Missing implicit arguments whose several candidates of the implicit scope fail, which
//! dotty's `MissingImplicitArgument` shows by the failure of the largest tree after `I found:`.

use super::super::super::{Typer, errors};
use super::super::candidates::Candidate;
use super::super::rank::in_eligible_order;
use super::ImplicitClause;
use super::found_candidate::{applied_text, out_of_bounds, static_path};
use super::missing_given::candidate_shown;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use crate::typer::shown_types::MAX_ONE_LINE;
use tasty::{SymbolId, TypeId, TypeVars};

/// How a candidate fails, as dotty's `I found:` shows it.
struct Failure {
    /// The candidate's tree as dotty shows it.
    tree: String,
    /// What dotty adds after `But`.
    reason: String,
    /// How many nodes the candidate's tree has (dotty's `treeSize`).
    size: usize,
}

impl ImplicitClause {
    /// Reports that no implicit supplies parameter `param` of type `formal` where several
    /// candidates of its implicit scope fit `formal` and each fails: on a first implicit argument
    /// no implicit supplies, or on the bounds of its type parameters; dotty shows the failure of
    /// the largest tree, the first tried of those (`rank`'s `rfailures.maxBy(_.tree.treeSize)`).
    /// Returns an error tree; `None` where an implicit of the context may supply `formal` or a
    /// candidate fails otherwise.
    pub fn largest_failure(&self, t: &mut Typer<'_>, param: &str, formal: TypeId) -> Option<TNodeId> {
        let suppliers = t.suppliers_of_scope(formal, (self.meth, self.tree), self.ctx)?;
        let scope = t.implicit_scope(formal).ok()?;
        let tried: Vec<Candidate> = scope.into_iter().filter(|c| suppliers.contains(&c.sym)).collect();
        if tried.len() < 2 {
            return None;
        }

        let mut largest: Option<Failure> = None;
        for c in in_eligible_order(t, &tried) {
            let failure = failure(t, c.sym, formal, self.ctx)?;
            if largest.as_ref().is_none_or(|l| failure.size > l.size) {
                largest = Some(failure);
            }
        }
        let Failure { tree, reason, .. } = largest?;
        let place = self.place(t, param)?;
        let headline = self.not_found_text(t, param, formal, &place)?;
        let text = format!("{headline}.\nI found:\n\n    {tree}\n\nBut {reason}.");
        self.reported(t, errors::missing_implicit(text))
    }
}

/// The failure of candidate `s` for `formal` searched in `ctx`: its implicit clause applied
/// with a first argument no implicit supplies, or its type parameters outside their bounds;
/// `None` for another failure or a tree dotty shows on several lines.
fn failure(t: &mut Typer<'_>, s: SymbolId, formal: TypeId, ctx: Ctx) -> Option<Failure> {
    let path = static_path(t, s)?;
    let mark = t.constraint.mark();
    let applied = t.applied_candidate(s, formal).map(|a| (a.targs.len(), a.params));
    t.constraint.rollback(mark);
    if let Some((targs, params)) = applied {
        let mark = t.constraint.mark();
        let found = applied_text(t, s, formal, ctx);
        t.constraint.rollback(mark);
        let (args, missing) = found?;
        let tree = format!("{path}{args}");
        let type_apply = if targs == 0 { 0 } else { 1 + targs };
        let size = 1 + type_apply + 1 + params;
        let reason = format!("no implicit values were found that match type {missing}");
        return (tree.len() <= MAX_ONE_LINE).then_some(Failure { tree, reason, size });
    }

    let mark = t.constraint.mark();
    let tparams = out_of_bounds(t, s, formal);
    t.constraint.rollback(mark);
    let tparams = tparams?;
    let (candidate, shown) = (candidate_shown(t, s)?, t.message_text(formal)?);
    let size = 2 + tparams.split(", ").count();
    let reason = format!("{candidate} does not match type {shown}");
    Some(Failure { tree: format!("{path}[{tparams}]"), reason, size })
}
