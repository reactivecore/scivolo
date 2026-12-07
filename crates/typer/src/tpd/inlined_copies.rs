use super::{TNodeId, Tpd, Tree};
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;

/// What copies of trees inlining makes keep of their originals and how they pickle.
#[derive(Default)]
pub struct InlinedCopies {
    /// The templates of the classes in quotes before the synthetic members were added.
    templates: FxHashMap<TNodeId, TyperTemplate>,
    /// The type trees of copied module values, which their `new` does not share when pickled.
    unshared_modules: FxHashSet<TNodeId>,
    /// The qualifiers of copied `C.this` trees of copied classes, which pickle without a position.
    unpositioned_quals: FxHashSet<TNodeId>,
}

/// A class's template as the typer gave it, before the synthetic members were added.
#[derive(Clone)]
pub struct TyperTemplate {
    /// The `Template` tree.
    pub tree: Tree,
    /// The span of the class's name, empty at its start (dotty's `nameSpan.focus`).
    pub name: Span,
    /// Whether the class is an anonymous mirror, whose added parents its copy has once.
    pub anon_mirror: bool,
}

impl Tpd {
    /// Records the templates of the classes defined under `root` as they are now, for the copies
    /// inlining makes of them after the synthetic members are added.
    pub fn keep_typer_templates(&mut self, root: TNodeId) {
        for t in self.subtrees(root) {
            let Tree::TypeDef { rhs, .. } = *self.tree(t) else { continue };
            if matches!(self.tree(rhs), Tree::Template { .. }) {
                let anon_mirror = self.sym(t).is_some_and(|s| self.anon_mirror(s).is_some());
                let name = Span::at(self.span(t).point());
                let kept = TyperTemplate { tree: self.tree(rhs).clone(), name, anon_mirror };
                self.inlined_copies.templates.insert(rhs, kept);
            }
        }
    }

    /// The template `t` was when `keep_typer_templates` recorded it, if it did.
    pub fn typer_template(&self, t: TNodeId) -> Option<&TyperTemplate> {
        self.inlined_copies.templates.get(&t)
    }

    /// Marks `tpt`, the type tree of a module value inlining copied, as pickled apart from the
    /// value's `new` (dotty's `TreeTypeMap` copies the one tree they share apart).
    pub fn mark_unshared_module(&mut self, tpt: TNodeId) {
        self.inlined_copies.unshared_modules.insert(tpt);
    }

    /// Whether `tpt`, the type tree of a module value, is pickled apart from the value's `new`.
    pub fn is_unshared_module(&self, tpt: TNodeId) -> bool {
        self.inlined_copies.unshared_modules.contains(&tpt)
    }

    /// Marks `qual`, the qualifier of a copied `C.this` of a copied class `C`, as pickled without
    /// a position (dotty's `TreeMap` keeps the qualifier, whose type then is not the copy's, and
    /// `TreePickler` pickles a new tree of the copy's type in its place).
    pub fn mark_unpositioned_qual(&mut self, qual: TNodeId) {
        self.inlined_copies.unpositioned_quals.insert(qual);
    }

    /// Whether `qual`, the qualifier of a `C.this`, is pickled without a position.
    pub fn is_unpositioned_qual(&self, qual: TNodeId) -> bool {
        self.inlined_copies.unpositioned_quals.contains(&qual)
    }
}
