// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! The inline calls whose expansion failed while an implicit argument found after the typer was
//! expanded, each a failing candidate of the searches that follow.

use super::super::Typer;
use super::super::refusal::Refusal;
use crate::ctx::Ctx;
use crate::tpd::{TNodeId, Tpd, Tree};
use rustc_hash::FxHashSet;
use tasty::tags::INLINE;
use tasty::{SymbolId, Type, TypeId, Universe};

/// The failure of a candidate whose inline expansion reports an error (dotty's search typing
/// the candidate in the inlining phase, where its expansion's errors fail it).
pub const FAILED_EXPANSION: Refusal = Refusal::misfit("implicit whose inline expansion fails");

/// The inline methods and the types of their calls whose expansion failed, and of the implicit
/// arguments whose expansion did not.
#[derive(Default)]
pub struct FailedInlines {
    failed: Vec<(SymbolId, TypeId)>,
    passed: FxHashSet<(SymbolId, TypeId)>,
    /// The candidates that failed their inline expansion in the searches of the code of the
    /// `typeChecks` being typed, for the messages of those searches.
    rejected: Vec<(SymbolId, TypeId)>,
    /// The candidates of the last search after the typer that failed their inline expansion, in
    /// the order found.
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
    /// Records the candidates of the last search after the typer that failed their expansion.
    pub fn set_expanded(&mut self, candidates: Vec<ExpansionFailure>) {
        self.expanded = candidates;
    }

    /// The candidates of the last search after the typer that failed their expansion, in the
    /// order found.
    pub fn expanded(&self) -> &[ExpansionFailure] {
        &self.expanded
    }

    /// Records that the call of inline method `method` of type `tpe` failed.
    pub fn add(&mut self, method: SymbolId, tpe: TypeId) {
        self.failed.push((method, tpe));
    }

    /// Tells whether a candidate calling `method` failed in a search of the checked code.
    pub fn is_rejected(&self, method: SymbolId) -> bool {
        self.rejected.iter().any(|&(m, _)| m == method)
    }

    /// The number of candidates recorded as failed in the searches of the checked code.
    pub fn rejected_len(&self) -> usize {
        self.rejected.len()
    }

    /// Forgets the candidates recorded as failed after the first `len`.
    pub fn truncate_rejected(&mut self, len: usize) {
        self.rejected.truncate(len);
    }

    /// The number of failed calls recorded.
    pub fn len(&self) -> usize {
        self.failed.len()
    }

    /// Whether no failed call is recorded.
    pub fn is_empty(&self) -> bool {
        self.failed.is_empty()
    }

    /// Forgets the failed calls recorded after the first `len`.
    pub fn truncate(&mut self, len: usize) {
        self.failed.truncate(len);
    }

    /// Records that the implicit argument calling `method` of type `tpe` expanded without errors.
    pub fn pass(&mut self, method: SymbolId, tpe: TypeId) {
        self.passed.insert((method, tpe));
    }

    /// Whether the implicit argument calling `method` of type `tpe` expanded without errors.
    pub fn passed(&self, method: SymbolId, tpe: TypeId) -> bool {
        self.passed.contains(&(method, tpe))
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

/// Candidate tree `tree`, a misfit if it calls an inline method whose call of the same type
/// failed.
pub fn unless_failed(t: &mut Typer<'_>, tree: TNodeId) -> Result<TNodeId, Refusal> {
    if t.history.failed_inlines.is_empty() {
        return Ok(tree);
    }
    let Some(method) = candidate_method(&t.tpd, tree) else { return Ok(tree) };
    let tpe = t.tpd.tpe(tree);
    let tpe = t.types().zonk(tpe);
    let failed: Vec<TypeId> =
        t.history.failed_inlines.failed.iter().filter(|f| f.0 == method).map(|f| f.1).collect();
    let same =
        |t: &mut Typer<'_>, f: TypeId| t.types().frozen_conforms(tpe, f) && t.types().frozen_conforms(f, tpe);
    match failed.into_iter().any(|f| same(t, f)) {
        true => Err(FAILED_EXPANSION),
        false => Ok(tree),
    }
}

/// Expands candidate tree `tree` in `ctx` where dotty's search does (`Inlines.needsInlining`): a call
/// of an inline method in the code of a `typeChecks` in the expansion of an inline method that is not
/// transparent, which is typed in the inlining phase; gives another tree back. A misfit, recorded for
/// the message of the search, if the expansion reports an error. Each search expands anew, as another
/// scope may have other implicits for the calls of `summonInline` in it.
pub fn expanded_after_typer(t: &mut Typer<'_>, tree: TNodeId, ctx: Ctx) -> Result<TNodeId, Refusal> {
    let expands = t.checked_code.is_some()
        && ctx.after_typer
        && ctx.staging == 0
        && t.enclosing_inline(ctx.owner).is_none();
    let method = candidate_method(&t.tpd, tree).filter(|&m| t.u.symbol(m).flags.has(INLINE));
    let Some(method) = method.filter(|_| expands) else { return Ok(tree) };

    t.define_tree(tree, true)?;
    let failed = t.history.failed_inlines.len();
    let expanded = t.with_inlining(false, |i| i.expanded_candidate(tree, ctx.owner));
    t.history.failed_inlines.truncate(failed);
    if let Some(expanded) = expanded.map_err(|e| e.refusal)? {
        return Ok(expanded);
    }
    let tpe = t.tpd.tpe(tree);
    t.history.failed_inlines.rejected.push((method, tpe));
    Err(FAILED_EXPANSION)
}
