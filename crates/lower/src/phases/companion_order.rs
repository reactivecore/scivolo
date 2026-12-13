// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/FirstTransform.scala
//   compiler/src/dotty/tools/dotc/transform/LambdaLift.scala
//! The statement order of dotty's `FirstTransform.reorderAndComplete`: the class of an object
//! moves after its companion class when that class follows it; local classes ordered alike.

use super::local_free::{Local, within};
use super::package_order::PackageLayout;
use super::walk::{is_class_def, subtrees};
use crate::Lower;
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use syntax::source::Offset;
use tasty::{SymbolId, module_name};
use typer::tpd::{List, TNodeId, Tree};

/// What dotty moves in a unit before its other phases, which `tree_offset` converts offsets by.
#[derive(Default)]
pub struct MovedStats {
    classes: Vec<MovedClass>,
    /// The packages whose top-level definitions dotty's `Desugar` moves into a package object.
    pub packages: Vec<PackageLayout>,
}

/// An object class moved after its companion class.
struct MovedClass {
    class: SymbolId,
    span: Span,
    /// The end of the companion class.
    end: Offset,
}

/// Reorders the statements of every package, template and block of unit `root`.
pub fn transform(l: &mut Lower, root: TNodeId) {
    for t in subtrees(l.tpd, root) {
        match *l.tpd.tree(t) {
            Tree::PackageDef { pid, stats } => {
                super::package_order::record(l, stats);
                if let Some(stats) = reorder(l, stats) {
                    l.tpd.get_mut(t).tree = Tree::PackageDef { pid, stats };
                }
            }
            Tree::Template { constr, parents, self_, body } => {
                if let Some(body) = reorder(l, body) {
                    l.tpd.get_mut(t).tree = Tree::Template { constr, parents, self_, body };
                }
            }
            Tree::Block { stats, expr } => {
                if let Some(stats) = reorder(l, stats) {
                    l.tpd.get_mut(t).tree = Tree::Block { stats, expr };
                }
            }
            _ => {}
        }
    }
}

/// `stats` with each module class moved after the first companion class that follows it, if
/// one moved.
fn reorder(l: &mut Lower, stats: List) -> Option<List> {
    let stats = l.tpd.items(stats).to_vec();
    let class = |l: &Lower, t: TNodeId| l.tpd.sym(t).filter(|_| is_class_def(l.tpd, t));
    let mut after: Vec<Option<TNodeId>> = vec![None; stats.len()];
    let mut moved = vec![false; stats.len()];
    for (i, &m) in stats.iter().enumerate() {
        let Some(mc) = class(l, m).filter(|&c| l.u.is_module_class(c)) else { continue };
        let Some(name) = module_name(&l.u.symbol(mc).name).map(str::to_owned) else { continue };
        let companion = stats.iter().enumerate().skip(i + 1).find(|&(j, &c)| {
            after[j].is_none()
                && class(l, c).is_some_and(|c| !l.u.is_module_class(c) && l.u.symbol(c).name == name)
        });
        if let Some((j, &c)) = companion {
            after[j] = Some(m);
            moved[i] = true;
            let (m, c) = (l.tpd.span(m), l.tpd.span(c));
            if m.exists() && c.exists() && m.end() <= c.end() {
                l.moved_stats.classes.push(MovedClass { class: mc, span: m, end: c.end() });
            }
        }
    }
    if !moved.contains(&true) {
        return None;
    }
    let mut out = Vec::with_capacity(stats.len());
    for (i, &s) in stats.iter().enumerate() {
        if !moved[i] {
            out.push(s);
        }
        out.extend(after[i]);
    }
    Some(l.tpd.list(&out))
}

/// Orders the indices of `locals` of unit `root` as their definitions, an object's class after
/// its companion class if that follows it in the same block (as dotty's `Namer` enters them).
pub fn definition_order(l: &Lower, root: TNodeId, locals: &[Local]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..locals.len()).collect();
    for (m, c) in companions(l, root, locals) {
        let from = order.iter().position(|&i| i == m).expect("a local object");
        order.remove(from);
        let to = order.iter().position(|&i| i == c).expect("a local class");
        order.insert(to + 1, m);
    }
    order
}

/// The indices of the classes of the local objects among `locals` of unit `root` with a companion
/// class after them in their block, each with the companion's.
fn companions(l: &Lower, root: TNodeId, locals: &[Local]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut blocks = None;
    for (i, local) in locals.iter().enumerate().filter(|(_, c)| l.u.is_module_class(c.class)) {
        let m = local.class;
        let Some(name) = module_name(&l.u.symbol(m).name) else { continue };
        let blocks = blocks.get_or_insert_with(|| blocks_of(l, root));
        let owner = (l.u.symbol(m).owner, blocks.get(&local.td));
        let class = (i + 1..locals.len()).find(|&j| {
            let c = locals[j].class;
            let same = (l.u.symbol(c).owner, blocks.get(&locals[j].td)) == owner;
            !l.u.is_module_class(c) && l.u.symbol(c).name == name && same
        });
        out.extend(class.map(|j| (i, j)));
    }
    out
}

/// The block holding each statement of a block of unit `root`.
fn blocks_of(l: &Lower, root: TNodeId) -> FxHashMap<TNodeId, TNodeId> {
    let mut out = FxHashMap::default();
    for b in subtrees(l.tpd, root) {
        if let Tree::Block { stats, .. } = *l.tpd.tree(b) {
            out.extend(l.tpd.items(stats).iter().map(|&s| (s, b)));
        }
    }
    out
}

/// Offset `at` of the unit's source, of what `sym` defines if any, moved with the classes
/// `reorder` moved and the top-level definitions `package_order` moved, so that offsets compare
/// in the order of the trees; at the start of a moved class, where its object's value stays,
/// only what is defined in the class moves.
pub fn tree_offset(l: &Lower, at: Offset, sym: Option<SymbolId>) -> Offset {
    let moved = class_offset(l, at, sym);
    super::package_order::tree_offset(l, moved, |at| class_offset(l, at, None))
}

/// Offset `at`, of what `sym` defines if any, moved with the classes `reorder` moved.
fn class_offset(l: &Lower, mut at: Offset, sym: Option<SymbolId>) -> Offset {
    for &MovedClass { class, span: m, end } in l.moved_stats.classes.iter().rev() {
        let start = m.start() + u32::from(!sym.is_some_and(|s| within(l, s, class)));
        if (start..m.end()).contains(&at) {
            at += end - m.end();
        } else if (m.end()..end).contains(&at) {
            at -= m.end() - m.start();
        }
    }
    at
}
