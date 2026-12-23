//! The walks of the phases over a class definition, the class definitions and subtrees of typed
//! trees, and the symbols trees refer to.

use crate::{Lower, Result};
use rustc_hash::{FxHashMap, FxHashSet};
use std::ops::ControlFlow;
use syntax::ast::constant::Constant;
use tasty::{SymbolId, TypeId, Universe};
use typer::tpd::{self, Leave, TNodeId, Tpd, Tree, Visit, Walk, traverse, traverse_up};

impl AsRef<Tpd> for Lower<'_> {
    fn as_ref(&self) -> &Tpd {
        self.tpd
    }
}

impl AsMut<Tpd> for Lower<'_> {
    fn as_mut(&mut self) -> &mut Tpd {
        self.tpd
    }
}

/// `typer::tpd::traverse` from class definition `td`, owned by its class, that does not enter
/// the type and class definitions nested in it.
pub fn walk_class<'a>(l: &mut Lower<'a>, td: TNodeId, enter: &mut Visit<Lower<'a>>) {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    traverse(l, td, class, &mut outside_nested(td, enter));
}

/// `walk_class` as `typer::tpd::traverse_up`, also calling `leave` on each tree entered, the
/// nested definitions skipped too.
pub fn walk_class_up<'a>(
    l: &mut Lower<'a>,
    td: TNodeId,
    enter: &mut Visit<Lower<'a>>,
    leave: &mut Leave<Lower<'a>>,
) {
    let class = l.tpd.sym(td).expect("a class definition's symbol");
    traverse_up(l, td, class, &mut outside_nested(td, enter), leave);
}

/// `walk_class` of a fallible `enter`, ended by its first error.
pub fn try_walk_class<'a>(
    l: &mut Lower<'a>,
    td: TNodeId,
    enter: &mut dyn FnMut(&mut Lower<'a>, TNodeId, SymbolId) -> Result<Walk>,
) -> Result<()> {
    let mut result = Ok(());
    walk_class(l, td, &mut |l, t, owner| {
        enter(l, t, owner).unwrap_or_else(|e| {
            result = Err(e);
            Walk::Stop
        })
    });
    result
}

/// `walk_class_up` entering every tree, of a fallible `leave`, ended by its first error.
pub fn try_walk_class_up<'a>(
    l: &mut Lower<'a>,
    td: TNodeId,
    leave: &mut dyn FnMut(&mut Lower<'a>, TNodeId, SymbolId) -> Result<()>,
) -> Result<()> {
    let mut result = Ok(());
    walk_class_up(l, td, &mut |_, _, _| Walk::Children, &mut |l, t, owner| match leave(l, t, owner) {
        Ok(()) => ControlFlow::Continue(()),
        Err(e) => {
            result = Err(e);
            ControlFlow::Break(())
        }
    });
    result
}

/// `enter`, skipping the type and class definitions nested in class definition `td`.
fn outside_nested<'a, 'f>(
    td: TNodeId,
    enter: &'f mut Visit<'_, Lower<'a>>,
) -> impl FnMut(&mut Lower<'a>, TNodeId, SymbolId) -> Walk + 'f {
    move |l, t, owner| {
        if t != td && matches!(l.tpd.tree(t), Tree::TypeDef { .. }) { Walk::Skip } else { enter(l, t, owner) }
    }
}

/// Whether `t` defines a class.
pub fn is_class_def(tpd: &Tpd, t: TNodeId) -> bool {
    matches!(*tpd.tree(t), Tree::TypeDef { rhs, .. } if matches!(tpd.tree(rhs), Tree::Template { .. }))
}

/// The function `t` applies to type arguments, else `t`.
pub fn without_type_args(tpd: &Tpd, t: TNodeId) -> TNodeId {
    match *tpd.tree(t) {
        Tree::TypeApply { fun, .. } => fun,
        _ => t,
    }
}

/// The direct subtrees of `t`, in order, but the call of an `Inlined` tree.
pub fn children(tpd: &Tpd, t: TNodeId) -> tpd::Children {
    tpd.traversed(t)
}

/// `t` and the trees in it, outer trees first (`Tpd::traversed_subtrees`).
pub fn subtrees(tpd: &Tpd, t: TNodeId) -> Vec<TNodeId> {
    tpd.traversed_subtrees(t)
}

/// The class definitions of unit `root`, local ones too, each before the classes it contains.
pub fn class_defs(tpd: &Tpd, root: TNodeId) -> Vec<TNodeId> {
    ordered_class_defs(tpd, root).outer_first
}

/// The class definitions of a unit in two orders.
pub struct ClassDefs {
    /// Each before the classes it contains.
    pub outer_first: Vec<TNodeId>,
    /// Each after the classes it contains (PostTyper's order).
    pub inner_first: Vec<TNodeId>,
}

/// Finds the class definitions of unit `root`, local ones too.
pub fn ordered_class_defs(tpd: &Tpd, root: TNodeId) -> ClassDefs {
    let mut defs = ClassDefs { outer_first: Vec::new(), inner_first: Vec::new() };
    let (mut todo, mut kids) = (vec![(root, false)], Vec::new());
    while let Some((t, done)) = todo.pop() {
        match *tpd.tree(t) {
            _ if done => {
                defs.inner_first.push(t);
                continue;
            }
            Tree::TypeDef { rhs, .. } if !matches!(tpd.tree(rhs), Tree::Template { .. }) => continue,
            Tree::TypeDef { .. } => {
                defs.outer_first.push(t);
                todo.push((t, true));
            }
            _ => {}
        }
        kids.clear();
        tpd.extend_traversed(t, &mut kids);
        todo.extend(kids.iter().rev().map(|&c| (c, false)));
    }
    defs
}

/// Keeps the class definitions of `classes` that are not inside the `dropped` trees.
pub fn retain_outside(tpd: &Tpd, classes: &mut Vec<TNodeId>, dropped: Vec<TNodeId>) {
    let inside: FxHashSet<TNodeId> = dropped.into_iter().flat_map(|d| subtrees(tpd, d)).collect();
    classes.retain(|td| !inside.contains(td));
}

/// Keeps the class definitions of `classes` that are still in the tree of unit `root`.
pub fn retain_in_tree(tpd: &Tpd, root: TNodeId, classes: &mut Vec<TNodeId>) {
    let present: FxHashSet<TNodeId> = class_defs(tpd, root).into_iter().collect();
    classes.retain(|td| present.contains(td));
}

/// Sorts `classes` in the order of the tree of unit `root`, each before the classes it contains.
pub fn sort_in_tree(tpd: &Tpd, root: TNodeId, classes: &mut [TNodeId]) {
    let at: FxHashMap<TNodeId, usize> =
        class_defs(tpd, root).into_iter().enumerate().map(|(i, td)| (td, i)).collect();
    classes.sort_by_key(|td| at.get(td).copied().unwrap_or(usize::MAX));
}

/// Whether `t` is a type tree: a type, applied or singleton type tree, or a reference to a type
/// such as the path type `a.C`.
pub fn is_type_tree(l: &Lower, t: TNodeId) -> bool {
    match l.tpd.tree(t) {
        Tree::SingletonTypeTree { .. } | Tree::AppliedTypeTree { .. } | Tree::TypeTree { .. } => true,
        Tree::Select { .. } | Tree::Ident { .. } => {
            l.tpd.sym(t).is_some_and(|s| !l.u.symbol(s).kind.is_term())
        }
        _ => false,
    }
}

/// Whether `a` and `b` are the same identifiers, selections, literals, applications or type
/// applications, type arguments of the same types (dotty's `===`).
pub fn same(tpd: &Tpd, u: &mut Universe, a: TNodeId, b: TNodeId) -> bool {
    match (tpd.tree(a), tpd.tree(b)) {
        (Tree::Ident { .. }, Tree::Ident { .. }) => tpd.sym(a) == tpd.sym(b),
        (&Tree::Select { qualifier: q1, .. }, &Tree::Select { qualifier: q2, .. }) => {
            tpd.sym(a) == tpd.sym(b) && same(tpd, u, q1, q2)
        }
        (Tree::Literal { value: c1 }, Tree::Literal { value: c2 }) => match (c1, c2) {
            (Constant::Double(x), Constant::Double(y)) => x.to_bits() == y.to_bits(),
            (Constant::Float(x), Constant::Float(y)) => x.to_bits() == y.to_bits(),
            _ => c1 == c2,
        },
        (&Tree::Apply { fun: f1, args: a1 }, &Tree::Apply { fun: f2, args: a2 }) => {
            let (a1, a2) = (tpd.items(a1), tpd.items(a2));
            same(tpd, u, f1, f2)
                && a1.len() == a2.len()
                && a1.iter().zip(a2).all(|(&x, &y)| same(tpd, u, x, y))
        }
        (&Tree::TypeApply { fun: f1, args: a1 }, &Tree::TypeApply { fun: f2, args: a2 }) => {
            let (a1, a2) = (tpd.items(a1), tpd.items(a2));
            same(tpd, u, f1, f2)
                && a1.len() == a2.len()
                && a1.iter().zip(a2).all(|(&x, &y)| same_type(u, tpd.tpe(x), tpd.tpe(y)))
        }
        _ => false,
    }
}

/// Whether `a` and `b` are the same type, each a subtype of the other (dotty's `=:=`).
pub fn same_type(u: &mut Universe, a: TypeId, b: TypeId) -> bool {
    a == b || u.is_subtype(a, b) && u.is_subtype(b, a)
}
