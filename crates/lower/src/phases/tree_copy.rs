// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeTypeMap.scala
//! Copies of typed trees whose local definitions get fresh symbols, with symbols substituted and
//! an owner changed (dotty's `TreeTypeMap` of `subst` and `changeOwner`).

use super::walk::subtrees;
use crate::{Lower, Result};
use tasty::{Kind, SymbolId, TypeId};
use typer::tpd::{self, TNodeId, Tree, TreeTypeMap};

/// A copy of `t` through `m`, its local definitions, classes with their members, given fresh
/// symbols (dotty's `TreeTypeMap.transformDefs`).
pub fn copy(l: &mut Lower, m: &mut TreeTypeMap, t: TNodeId) -> Result<TNodeId> {
    let mut made = Vec::new();
    for s in subtrees(l.tpd, t) {
        if let Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::Bind { .. } | Tree::TypeDef { .. } =
            l.tpd.tree(s)
            && let Some(d) = l.tpd.sym(s)
            && !m.syms.contains_key(&d)
        {
            m.declared_fresh_with_members(l.u, d, &mut made);
        }
    }
    for (old, new) in made {
        complete_fresh(l, m, old, new);
    }
    Ok(copy_node(l, m, t))
}

/// Completes fresh symbol `n` of `s`: a class's parents and self type, else its type, mapped
/// through `m`, and whether it is abstract (dotty's `mapSymbols`).
fn complete_fresh(l: &mut Lower, m: &TreeTypeMap, s: SymbolId, n: SymbolId) {
    if l.u.symbol(s).kind == Kind::Class {
        let parents = l.u.parents(s).into_iter().map(|p| map_type(l, m, p)).collect();
        l.u.set_parents(n, parents);
        if let Some(t) = l.u.given_self_type(s) {
            let t = map_type(l, m, t);
            l.u.set_self_type(n, t);
        }
    } else {
        let info = l.u.info(s);
        let info = map_type(l, m, info);
        l.u.set_info(n, info);
    }
    if l.u.is_deferred(s) || l.u.is_tasty_deferred(s) {
        l.u.set_deferred(n, true);
    }
}

fn copy_node(l: &mut Lower, m: &TreeTypeMap, t: TNodeId) -> TNodeId {
    let node = l.tpd.get(t);
    let (tree, tpe, sym) = (node.tree.clone(), node.tpe, node.sym);
    let tree = match tree {
        Tree::ClassLiteral { tpe } if m.classes => Tree::ClassLiteral { tpe: map_type(l, m, tpe) },
        tree => tree,
    };
    let tpe = tpe.map(|t| map_type(l, m, t));
    let sym = sym.map(|s| m.syms.get(&s).copied().unwrap_or(s));
    let copy = l.tpd.copy_node(t, tree, tpe, sym);
    if l.inlined.expanded.contains(&t) {
        l.inlined.expanded.insert(copy);
    }
    tpd::map_children(l, copy, &mut |l, c| copy_node(l, m, c));
    copy
}

fn map_type(l: &mut Lower, m: &TreeTypeMap, t: TypeId) -> TypeId {
    let mapped = l.u.map_type(t, &mut |u, part| m.renamed_ref(u, part));
    match m.classes {
        true => m.renamed_members(l.u, mapped),
        false => mapped,
    }
}
