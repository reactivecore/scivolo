// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/ExpandSAMs.scala
//! The match of a partial function whose cases hold expanded partial functions, made into the
//! bodies of `isDefinedAt` and `applyOrElse` without copying their classes.

use super::tree_copy::copy;
use super::walk::subtrees;
use crate::{Lower, Result};
use syntax::ast::tree::MatchKind;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree, TreeTypeMap};

/// Match `m` with its selector, patterns and guards copied through `copier`, its sub-matches the
/// same, its other case bodies kept, as `isDefinedAt` replaces them with `true`.
pub fn copy_tests(l: &mut Lower, copier: &mut TreeTypeMap, m: TNodeId) -> Result<TNodeId> {
    let Tree::Match { selector: Some(selector), cases, kind } = *l.tpd.tree(m) else {
        unreachable!("a match")
    };
    let selector = copy(l, copier, selector)?;
    let mut copied = Vec::new();
    for c in l.tpd.items(cases).to_vec() {
        let Tree::CaseDef { pat, guard, body } = *l.tpd.tree(c) else { unreachable!("a case") };
        let pat = copy(l, copier, pat)?;
        let guard = guard.map(|g| copy(l, copier, g)).transpose()?;
        let body = match l.tpd.tree(body) {
            Tree::Match { kind: MatchKind::Sub, .. } => copy_tests(l, copier, body)?,
            _ => body,
        };
        let case = l.tpd.node(Tree::CaseDef { pat, guard, body }, l.tpd.span(c), l.tpd.get(c).tpe, None);
        copied.push(case);
    }
    let cases = l.tpd.list(&copied);
    let tree = Tree::Match { selector: Some(selector), cases, kind };
    Ok(l.tpd.node(tree, l.tpd.span(m), l.tpd.get(m).tpe, None))
}

/// Match `rhs` of closure method `anon` itself made part of `method`: `pf_param` for the
/// closure's parameter `param`, the closure's definitions those of `method`.
pub fn moved(
    l: &mut Lower,
    rhs: TNodeId,
    (param, pf_param): (SymbolId, SymbolId),
    (anon, method): (SymbolId, SymbolId),
) -> TNodeId {
    for t in subtrees(l.tpd, rhs) {
        let sym = l.tpd.sym(t);
        if matches!(l.tpd.tree(t), Tree::Ident { .. }) && sym == Some(param) {
            let id = l.ident(pf_param, l.tpd.span(t));
            l.copy_node(t, id);
        } else if let Some(s) = sym.filter(|&s| l.u.symbol(s).owner == Some(anon) && t != rhs) {
            l.u.set_owner(s, method);
        }
    }
    rhs
}
