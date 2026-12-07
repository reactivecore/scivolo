// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/LambdaLift.scala
//! Moving the definitions of lifted local classes from their blocks to their packages, through
//! the parents of each tree of the unit, kept across the moves.

use super::walk::children;
use crate::Lower;
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::{Kind, SymbolId};
use typer::tpd::{TNodeId, Tree};

/// The trees of a unit by their parents, and its package definitions in `subtrees` order.
pub struct Placement {
    root: TNodeId,
    /// The first parent of each tree but the root, in `subtrees` order.
    parent: FxHashMap<TNodeId, TNodeId>,
    /// The other parents of the trees shared by several, in `subtrees` order.
    more: FxHashMap<TNodeId, Vec<TNodeId>>,
    package_defs: Vec<TNodeId>,
}

impl Placement {
    /// Finds the parents of each tree of unit `root`.
    pub fn of(l: &Lower, root: TNodeId) -> Self {
        let mut placement = Placement {
            root,
            parent: FxHashMap::default(),
            more: FxHashMap::default(),
            package_defs: Vec::new(),
        };
        let mut trees = vec![root];
        let mut i = 0;
        while i < trees.len() {
            let t = trees[i];
            if matches!(l.tpd.tree(t), Tree::PackageDef { .. }) {
                placement.package_defs.push(t);
            }
            let start = trees.len();
            l.tpd.extend_traversed(t, &mut trees);
            for &c in &trees[start..] {
                placement.link(c, t);
            }
            i += 1;
        }
        placement
    }

    /// The parents of `t`, in `subtrees` order.
    fn parents(&self, t: TNodeId) -> impl Iterator<Item = TNodeId> + '_ {
        let more = self.more.get(&t).map_or(&[][..], Vec::as_slice);
        self.parent.get(&t).copied().into_iter().chain(more.iter().copied())
    }

    /// Records `p` as a parent of `t`.
    fn link(&mut self, t: TNodeId, p: TNodeId) {
        match self.parent.get(&t) {
            None => _ = self.parent.insert(t, p),
            Some(&first) if first == p => {}
            Some(_) => {
                let more = self.more.entry(t).or_default();
                if !more.contains(&p) {
                    more.push(p);
                }
            }
        }
    }

    /// Forgets `p` as a parent of `t`.
    fn unlink(&mut self, t: TNodeId, p: TNodeId) {
        let more = self.more.get_mut(&t);
        if self.parent.get(&t) == Some(&p) {
            match more.filter(|m| !m.is_empty()) {
                Some(m) => _ = self.parent.insert(t, m.remove(0)),
                None => _ = self.parent.remove(&t),
            }
        } else if let Some(m) = more {
            m.retain(|&q| q != p);
        }
    }

    /// The trees `td` is in, itself and the root too; `None` if a parent recorded on the way no
    /// longer has its child or a tree on the way is not from the root.
    fn ancestors(&self, l: &Lower, td: TNodeId) -> Option<FxHashSet<TNodeId>> {
        let mut found = FxHashSet::from_iter([td]);
        let mut todo = vec![td];
        while let Some(t) = todo.pop() {
            if t == self.root {
                continue;
            }
            let mut parents = self.parents(t).peekable();
            parents.peek()?;
            for p in parents {
                if !children(l.tpd, p).contains(&t) {
                    return None;
                }
                if found.insert(p) {
                    todo.push(p);
                }
            }
        }
        Some(found)
    }
}

/// Moves class definition `td` of `class` from its block to its package; the block and the index
/// of the statement it was before.
pub fn lift(
    l: &mut Lower,
    placement: &mut Placement,
    td: TNodeId,
    class: SymbolId,
) -> Option<(TNodeId, usize)> {
    let mut package = class;
    while l.u.symbol(package).kind != Kind::Package {
        package = l.u.symbol(package).owner.expect("a class's owner");
    }
    let owner = l.u.symbol(class).owner.expect("a class's owner");
    l.u.set_owner(class, package);
    l.u.enter(class);
    l.lifted.local_classes.insert(class, owner);
    l.u.set_owner_before_lifting(class, owner);

    let ancestors = placement.ancestors(l, td).unwrap_or_else(|| {
        *placement = Placement::of(l, placement.root);
        placement.ancestors(l, td).unwrap_or_default()
    });
    let in_package = |t: TNodeId| {
        matches!(*l.tpd.tree(t), Tree::PackageDef { pid, .. }
            if l.tpd.sym(t) == Some(package) || l.tpd.sym(pid) == Some(package))
    };
    let mut defs = placement.package_defs.iter().copied().filter(|&t| in_package(t));
    let first = defs.clone().next();
    let target = defs.rfind(|t| ancestors.contains(t)).or(first);

    let mut from = None;
    for b in placement.parents(td).collect::<Vec<_>>() {
        if let Some(index) = remove_stat(l, b, td) {
            from = Some((b, index));
            placement.unlink(td, b);
        }
    }
    if let Some(target) = target {
        append_stat(l, target, td);
        placement.link(td, target);
    }
    from
}

/// Removes statement `td` from block `b`; its index.
fn remove_stat(l: &mut Lower, b: TNodeId, td: TNodeId) -> Option<usize> {
    let Tree::Block { stats, expr } = *l.tpd.tree(b) else { return None };
    let mut kept = l.tpd.items(stats).to_vec();
    let index = kept.iter().position(|&s| s == td)?;
    kept.remove(index);
    let stats = l.tpd.list(&kept);
    l.tpd.get_mut(b).tree = Tree::Block { stats, expr };
    Some(index)
}

/// Appends statement `td` to package definition `p`.
fn append_stat(l: &mut Lower, p: TNodeId, td: TNodeId) {
    let Tree::PackageDef { pid, stats } = *l.tpd.tree(p) else { return };
    let mut all = l.tpd.items(stats).to_vec();
    all.push(td);
    let stats = l.tpd.list(&all);
    l.tpd.get_mut(p).tree = Tree::PackageDef { pid, stats };
}
