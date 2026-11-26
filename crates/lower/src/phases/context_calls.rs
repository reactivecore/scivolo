// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ContextFunctionResults.scala
//! The calls of the methods `context_results` flattens through their context closures.

use super::erased_context_results::is_erased_context_function;
use super::function_classes::function_class_arity;
use crate::Lower;
use names::nme;
use rustc_hash::FxHashMap;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

/// A flattened method: its symbol, its original parameter clauses, how many closures.
pub struct Flattened {
    pub m: SymbolId,
    pub clauses: usize,
    pub depth: usize,
}

/// The indices in the flattened methods of each method, and their largest number of closures.
pub struct Index {
    pub by_method: FxHashMap<SymbolId, Vec<usize>>,
    max_depth: usize,
}

impl Index {
    /// Indexes the methods of `flattened`.
    pub fn new(flattened: &[Flattened]) -> Self {
        let mut by_method = FxHashMap::<SymbolId, Vec<usize>>::default();
        flattened.iter().enumerate().for_each(|(i, f)| by_method.entry(f.m).or_default().push(i));
        Index { by_method, max_depth: flattened.iter().map(|f| f.depth).max().unwrap_or(0) }
    }
}

/// Finds the `apply` calls of a call `t` of a flattened method through its context closures,
/// innermost first, and the reference to the method, the first of `flattened` it calls.
pub fn flat_call(
    l: &mut Lower,
    t: TNodeId,
    flattened: &[Flattened],
    index: &Index,
) -> Option<(Vec<TNodeId>, TNodeId)> {
    let (by_method, max_depth) = (&index.by_method, index.max_depth);
    let (mut applies, mut r, mut found) = (Vec::new(), t, None::<(usize, TNodeId)>);
    loop {
        let mut inner = r;
        while let Tree::Block { expr, .. } = *l.tpd.tree(inner) {
            inner = expr;
        }
        let depth = applies.len();
        let first = reference(l, inner).and_then(|(m, clauses)| {
            let fits = |&&i: &&usize| flattened[i].depth == depth && flattened[i].clauses == clauses;
            by_method.get(&m)?.iter().find(fits).copied()
        });
        if let Some(i) = first.filter(|&i| found.is_none_or(|(j, _)| i < j)) {
            found = Some((i, inner));
        }
        if depth == max_depth {
            break;
        }
        let Tree::Apply { fun, .. } = *l.tpd.tree(r) else { break };
        let Tree::Select { qualifier, .. } = *l.tpd.tree(fun) else { break };
        if !is_context_apply(l, fun) {
            break;
        }
        applies.push(r);
        r = qualifier;
    }
    let (i, inner) = found?;
    applies.truncate(flattened[i].depth);
    applies.reverse();
    Some((applies, l.tpd.meth_part(inner)))
}

/// The method `t` applies and to how many parameter clauses.
fn reference(l: &Lower, mut t: TNodeId) -> Option<(SymbolId, usize)> {
    let mut applied = 0;
    loop {
        match *l.tpd.tree(t) {
            Tree::Apply { fun, .. } => (applied, t) = (applied + 1, fun),
            Tree::TypeApply { fun, .. } => t = fun,
            Tree::Ident { .. } | Tree::Select { .. } => return Some((l.tpd.sym(t)?, applied)),
            _ => return None,
        }
    }
}

/// Whether `t` selects the `apply` of a `ContextFunctionN` or of a context function type with
/// erased parameters.
fn is_context_apply(l: &mut Lower, t: TNodeId) -> bool {
    let Some(s) = l.tpd.sym(t) else {
        let Some((prefix, name)) = l.u.term_ref(l.tpd.tpe(t)) else { return false };
        return l.u.name(name) == nme::APPLY && is_erased_context_function(l, prefix);
    };
    let owner = l.u.symbol(s).owner;
    l.u.symbol(s).name == nme::APPLY
        && owner.and_then(|c| function_class_arity(l, c)).is_some_and(|(_, context)| context)
}
