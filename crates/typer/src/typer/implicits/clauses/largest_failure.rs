// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Missing implicit arguments whose several candidates of the implicit scope fail, which
//! dotty's `MissingImplicitArgument` shows by the failure of the largest tree after `I found:`.

use super::super::super::Typer;
use super::super::super::implicit_suppliers::Suppliers;
use super::super::candidates::Candidate;
use super::super::member_names::{ORDERED_NAMES, implicit_names};
use super::super::rank::in_eligible_order;
use super::ImplicitClause;
use super::found_candidate::{applied_text, out_of_bounds, static_path};
use super::missing_given::candidate_shown;
use crate::ctx::Ctx;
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
    /// Words that no implicit supplies parameter `param` of type `formal` where several of
    /// `suppliers`, all of its implicit scope, fit `formal` and each fails: on a first implicit
    /// argument no implicit supplies, or on the bounds of its type parameters; dotty shows the
    /// failure of the largest tree, the first tried of those (`rank`'s
    /// `rfailures.maxBy(_.tree.treeSize)`). `None` where an implicit of the context or one the
    /// search does not see may supply `formal`, a candidate fails otherwise, or the largest tree
    /// is first only in an order of dotty's hash tables.
    pub fn largest_failure(
        &self,
        t: &mut Typer<'_>,
        param: &str,
        formal: TypeId,
        suppliers: &Suppliers,
    ) -> Option<String> {
        let found = suppliers.found.iter().map(|&(s, seen)| seen.then_some(s)).collect::<Option<Vec<_>>>()?;
        let fitting: Vec<SymbolId> = found.into_iter().chain(suppliers.bounded.iter().copied()).collect();
        let visible = t.contextual_implicits(self.ctx, &mut |_, _| true).ok()?;
        if visible.iter().flatten().any(|v| fitting.contains(&v.sym)) {
            return None;
        }
        let scope = t.implicit_scope(formal).ok()?;
        let tried: Vec<Candidate> = scope.into_iter().filter(|c| fitting.contains(&c.sym)).collect();
        if tried.len() < 2 {
            return None;
        }

        let mut failures = Vec::new();
        for c in &tried {
            failures.push((c.sym, failure(t, c.sym, formal, self.ctx)?));
        }
        let first = largest_first(t, &tried, &failures)?;
        let reversed: Vec<Candidate> = tried.iter().rev().copied().collect();
        if largest_first(t, &reversed, &failures) != Some(first) && !in_declaration_order(t, first, &failures)
        {
            return None;
        }
        let Failure { tree, reason, .. } = failures.into_iter().find(|(s, _)| *s == first)?.1;
        let place = self.place(t, param)?;
        let headline = self.not_found_text(t, param, formal, &place)?;
        Some(format!("{headline}.\nI found:\n\n    {tree}\n\nBut {reason}."))
    }
}

/// The candidate of `failures` with the largest tree that dotty tries first, `group` in the
/// order dotty finds them.
fn largest_first(
    t: &mut Typer<'_>,
    group: &[Candidate],
    failures: &[(SymbolId, Failure)],
) -> Option<SymbolId> {
    let size = |s: SymbolId| failures.iter().find(|(f, _)| *f == s).map_or(0, |(_, f)| f.size);
    let mut first: Option<(SymbolId, usize)> = None;
    for c in in_eligible_order(t, group) {
        if first.is_none_or(|(_, largest)| size(c.sym) > largest) {
            first = Some((c.sym, size(c.sym)));
        }
    }
    first.map(|(s, _)| s)
}

/// Whether the candidates of `failures` with as large a tree as `first`'s are members of its
/// owner, which dotty finds in declaration order (up to `ORDERED_NAMES` implicit names).
fn in_declaration_order(t: &mut Typer<'_>, first: SymbolId, failures: &[(SymbolId, Failure)]) -> bool {
    let owner = t.u.symbol(first).owner;
    let size = failures.iter().find(|(s, _)| *s == first).map_or(0, |(_, f)| f.size);
    let same_owner = failures.iter().all(|(s, f)| f.size < size || t.u.symbol(*s).owner == owner);
    same_owner && owner.is_some_and(|o| implicit_names(t, o).len() <= ORDERED_NAMES)
}

/// The failure of candidate `s` for `formal` searched in `ctx`: its implicit clause applied
/// with a first argument no implicit supplies, or its type parameters outside their bounds;
/// `None` for another failure or a tree dotty shows on several lines.
fn failure(t: &mut Typer<'_>, s: SymbolId, formal: TypeId, ctx: Ctx) -> Option<Failure> {
    let path = static_path(t, s)?;
    let mark = t.constraint.mark();
    let applied = t.applied_candidate(s, formal).map(|a| (a.targs.len(), 1 + a.rest.len()));
    t.constraint.rollback(mark);
    if let Some((targs, params)) = applied {
        let mark = t.constraint.mark();
        let found = applied_text(t, s, formal, ctx, None);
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
