//! The anonymous and local children of sealed classes that are written but not typed yet.

use crate::typer::Typer;
use names::nme;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{Ast, List, NodeId, Tree};
use tasty::SymbolId;
use tasty::tags::ENUM;

/// The simple names of the parents of the anonymous classes and the classes in blocks, also
/// those nested in them, of the unit's sources, each with its file; of a parent named by a type
/// alias or a renaming import also the names it stands for, as `T` of `new U {}` for `type U = T`.
pub struct UnnamedChildren(FxHashSet<(usize, String)>);

/// The unit's classes without symbols and its aliases, as the scan of its trees finds them.
#[derive(Default)]
struct Scan {
    /// The files and names of the parents.
    parents: Vec<(usize, String)>,
    /// The names of type aliases and renaming imports, each with the name it stands for.
    aliases: FxHashMap<String, Vec<String>>,
}

impl UnnamedChildren {
    fn collect(t: &Typer<'_>) -> Self {
        let mut scan = Scan::default();
        for id in t.ast.ids() {
            match *t.ast.tree(id) {
                Tree::New { tpt } => scan.add_class(t, tpt),
                Tree::Block { stats, .. } => scan.add_classes(t, stats),
                Tree::TypeDef { name, rhs, .. } => scan.add_alias(t, t.text(name.name), rhs),
                Tree::ImportSelector { imported, renamed: Some(renamed), .. } => {
                    if let Tree::Ident { name } = *t.ast.tree(renamed) {
                        scan.add_alias(t, t.text(name.name), imported);
                    }
                }
                _ => {}
            }
        }

        let mut names = FxHashSet::default();
        while let Some((file, name)) = scan.parents.pop() {
            let stands_for = scan.aliases.get(&name).cloned().unwrap_or_default();
            if names.insert((file, name)) {
                scan.parents.extend(stands_for.into_iter().map(|target| (file, target)));
            }
        }
        UnnamedChildren(names)
    }
}

impl Scan {
    /// Adds the parents of the class with template `template`, if it is one, and those of the
    /// classes nested in it.
    fn add_class(&mut self, t: &Typer<'_>, template: NodeId) {
        let Tree::Template { parents_or_derived, body, .. } = *t.ast.tree(template) else { return };
        let file = t.file_of(t.ast.span(template));
        for &p in t.ast.items(parents_or_derived) {
            self.parents.extend(parent_name(t, p).map(|name| (file, name.to_owned())));
        }
        self.add_classes(t, body);
    }

    /// Adds the classes and objects among the definitions `stats`.
    fn add_classes(&mut self, t: &Typer<'_>, stats: List) {
        for template in t.ast.items(stats).iter().filter_map(|&s| template_of(t.ast, s)) {
            self.add_class(t, template);
        }
    }

    /// Adds `name` as an alias of the class type `target` names, if it does.
    fn add_alias(&mut self, t: &Typer<'_>, name: &str, target: NodeId) {
        if let Some(target) = parent_name(t, target).filter(|&target| target != name) {
            self.aliases.entry(name.to_owned()).or_default().push(target.to_owned());
        }
    }
}

/// Whether the source of sealed class `cls` has an anonymous class or a class in a block with a
/// parent of its name, which is no symbol before the code around it is typed, as `new T {}` in a
/// later method; never of an enum, whose value cases with parents are anonymous classes too.
pub fn has_unnamed_child(t: &mut Typer<'_>, cls: SymbolId) -> bool {
    if t.u.symbol(cls).flags.has(ENUM) {
        return false;
    }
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

/// The simple name of the class that parent `p`, a type, a type lambda or a constructor call,
/// names.
fn parent_name<'a>(t: &'a Typer<'_>, p: NodeId) -> Option<&'a str> {
    match *t.ast.tree(p) {
        Tree::Apply { fun, .. } | Tree::TypeApply { fun, .. } => parent_name(t, fun),
        Tree::Select { qualifier, name } if t.text(name.name) == nme::CONSTRUCTOR => {
            parent_name(t, qualifier)
        }
        Tree::New { tpt } | Tree::AppliedTypeTree { tpt, .. } | Tree::LambdaTypeTree { body: tpt, .. } => {
            parent_name(t, tpt)
        }
        Tree::Ident { name } | Tree::Select { name, .. } => Some(t.text(name.name)),
        _ => None,
    }
}
