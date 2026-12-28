// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! The inline candidates of implicit searches after the typer, which expand in the search and fail if
//! their expansion reports an error.

use super::super::Typer;
use super::super::refusal::Refusal;
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tpd, Tree};
use tasty::tags::INLINE;
use tasty::{SymbolId, Type, TypeId, Universe};

/// The failure of a candidate whose inline expansion reports an error (dotty's search typing
/// the candidate in the inlining phase, where its expansion's errors fail it).
pub const FAILED_EXPANSION: Refusal = Refusal::misfit("implicit whose inline expansion fails");

/// The candidates of implicit searches that failed their inline expansion, for the messages of
/// those searches.
#[derive(Default)]
pub struct FailedInlines {
    /// Those of the searches of the code of the `typeChecks` being typed.
    rejected: Vec<SymbolId>,
    /// Those of the last search from an expansion after the typer, without those of nested
    /// searches, in the order tried.
    expanded: Vec<ExpansionFailure>,
}

/// A candidate whose inline expansion failed: its method, if its tree is a reference such as
/// `TD.firstD`, the prefix it is selected from (`TD`), and the size of its method's body if that
/// is only a `compiletime.error` of a literal.
#[derive(Clone, Copy)]
pub struct ExpansionFailure {
    pub method: SymbolId,
    pub prefix: Option<TypeId>,
    pub error_body: Option<usize>,
}

impl ExpansionFailure {
    /// Describes candidate tree `tree`, which failed its expansion, its method's body of
    /// `error_body` nodes if that is only a `compiletime.error`.
    pub fn of(u: &Universe, tpd: &Tpd, tree: TNodeId, error_body: Option<usize>) -> Option<Self> {
        let method = candidate_method(tpd, tree)?;
        let reference = matches!(tpd.tree(tree), Tree::Ident { .. } | Tree::Select { .. });
        let prefix = match *u.ty(tpd.tpe(tree)) {
            Type::Sym(Some(p), _) | Type::TermRef(p, _) if reference => Some(p),
            _ => None,
        };
        Some(ExpansionFailure { method, prefix, error_body })
    }
}

impl FailedInlines {
    /// Forgets the candidates that failed in the last search from an expansion.
    pub fn start_search(&mut self) {
        self.expanded.clear();
    }

    /// The candidates of the last search from an expansion that failed, in the order tried.
    pub fn expanded(&self) -> &[ExpansionFailure] {
        &self.expanded
    }

    /// Tells whether a candidate calling `method` failed in a search of the checked code.
    pub fn is_rejected(&self, method: SymbolId) -> bool {
        self.rejected.contains(&method)
    }

    /// The number of candidates recorded as failed in the searches of the checked code.
    pub fn rejected_len(&self) -> usize {
        self.rejected.len()
    }

    /// Forgets the candidates recorded as failed after the first `len`.
    pub fn truncate_rejected(&mut self, len: usize) {
        self.rejected.truncate(len);
    }
}

/// Determines the method that implicit argument `tree` calls, also when its call is already
/// expanded (a transparent inline candidate).
pub fn candidate_method(tpd: &Tpd, mut tree: TNodeId) -> Option<SymbolId> {
    while let Tree::Inlined { call: Some(call), .. } = *tpd.tree(tree) {
        tree = call;
    }
    tpd.sym(tpd.meth_part(tree))
}

/// Expands candidate tree `tree` in `ctx` where dotty's search does after the typer
/// (`Inlines.needsInlining`): a call of an inline method, transparent or not, in a search from an
/// expansion in the inlining phase or in the code of a `typeChecks` checked there; gives another
/// tree back. A misfit, recorded for the message of the search, if the expansion reports an error.
/// The searches in the expansion are nested in the open ones, whose by-name implicits they may refer
/// to; those in the code of a `typeChecks` see the open ones for the divergence check only.
pub fn expanded_after_typer(t: &mut Typer<'_>, tree: TNodeId, ctx: Ctx) -> Result<TNodeId, Refusal> {
    let expands = (t.checked_code.is_some() || t.around_search.is_some())
        && ctx.after_typer
        && ctx.staging == 0
        && t.enclosing_inline(ctx.owner).is_none();
    let method = candidate_method(&t.tpd, tree).filter(|&m| t.u.symbol(m).flags.has(INLINE));
    let Some(method) = method.filter(|_| expands) else { return Ok(tree) };

    t.define_tree(tree, true)?;
    let nested = t.history.open.len() > t.history.around_checked + 1;
    let failed = std::mem::take(&mut t.history.failed_inlines.expanded);
    let around = t.around_search.is_none().then(|| t.history.enter_checked_code());
    let failure = t.with_inlining(false, |i| {
        let body = i.error_body_size(tree);
        ExpansionFailure::of(i.u, i.tpd, tree, body)
    });
    let expanded = t.with_inlining(false, |i| i.expanded_candidate(tree, ctx.owner));
    if let Some(around) = around {
        t.history.leave_checked_code(around);
    }
    t.history.failed_inlines.expanded = failed;
    if let Some(expanded) = expanded.map_err(|e| e.refusal)? {
        return Ok(expanded);
    }

    let failed = &mut t.history.failed_inlines;
    match t.around_search {
        None => failed.rejected.push(method),
        Some(_) if nested || failed.expanded.iter().any(|f| f.method == method) => {}
        Some(_) => failed.expanded.extend(failure),
    }
    Err(FAILED_EXPANSION)
}
