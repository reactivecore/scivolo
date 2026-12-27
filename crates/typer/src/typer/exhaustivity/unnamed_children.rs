//! The anonymous and local children of sealed classes that are written but not typed yet.

use crate::typer::Typer;
use names::nme;
use rustc_hash::FxHashSet;
use syntax::ast::{Ast, NodeId, Tree};
use tasty::SymbolId;

/// The simple names of the parents of the anonymous classes and the classes in blocks of the
/// unit's sources, each with its file.
pub struct UnnamedChildren(FxHashSet<(usize, String)>);

impl UnnamedChildren {
    fn collect(t: &Typer<'_>) -> Self {
        let mut parents = FxHashSet::default();
        let mut add = |template: NodeId| {
            let Tree::Template { parents_or_derived, .. } = *t.ast.tree(template) else { return };
            let file = t.file_of(t.ast.span(template));
            for &p in t.ast.items(parents_or_derived) {
                parents.extend(parent_name(t, p).map(|name| (file, name.to_owned())));
            }
        };
        for id in t.ast.ids() {
            match *t.ast.tree(id) {
                Tree::New { tpt } => add(tpt),
                Tree::Block { stats, .. } => {
                    t.ast.items(stats).iter().filter_map(|&s| template_of(t.ast, s)).for_each(&mut add);
                }
                _ => {}
            }
        }
        UnnamedChildren(parents)
    }
}

/// Whether the source of sealed class `cls` has an anonymous class or a class in a block with a
/// parent of its name, which is no symbol before the code around it is typed, as `new T {}` in a
/// later method.
pub fn has_unnamed_child(t: &mut Typer<'_>, cls: SymbolId) -> bool {
    let Some(&def) = t.syms.def_trees.get(&cls) else { return false };
    let file = t.file_of(t.ast.span(def));
    let name = t.u.symbol(cls).name.clone();
    let children = t.unnamed_children.take().unwrap_or_else(|| UnnamedChildren::collect(t));
    let found = children.0.contains(&(file, name));
    t.unnamed_children = Some(children);
    found
}

/// The template of class or object definition `def`.
fn template_of(ast: &Ast, def: NodeId) -> Option<NodeId> {
    match *ast.tree(def) {
        Tree::TypeDef { rhs, .. } => Some(rhs),
        Tree::ModuleDef { imp, .. } => Some(imp),
        _ => None,
    }
}

/// The simple name of the class that parent `p`, a type or a constructor call, names.
fn parent_name<'a>(t: &'a Typer<'_>, p: NodeId) -> Option<&'a str> {
    match *t.ast.tree(p) {
        Tree::Apply { fun, .. } | Tree::TypeApply { fun, .. } => parent_name(t, fun),
        Tree::Select { qualifier, name } if t.text(name.name) == nme::CONSTRUCTOR => {
            parent_name(t, qualifier)
        }
        Tree::New { tpt } | Tree::AppliedTypeTree { tpt, .. } => parent_name(t, tpt),
        Tree::Ident { name } | Tree::Select { name, .. } => Some(t.text(name.name)),
        _ => None,
    }
}
