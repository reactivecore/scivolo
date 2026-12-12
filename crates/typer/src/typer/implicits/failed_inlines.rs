// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! The inline calls whose expansion failed while an implicit argument found after the typer was
//! expanded, each a failing candidate of the searches that follow.

use super::super::Typer;
use super::super::refusal::Refusal;
use crate::tpd::{TNodeId, Tpd, Tree};
use rustc_hash::FxHashSet;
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
