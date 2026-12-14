// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeInfo.scala
//   compiler/src/dotty/tools/dotc/core/Annotations.scala
//! The annotation trees annotated types hold, mapped with their types (dotty's
//! `Annotation.mapWith`).

use super::argument_map::ArgumentMap;
use super::{TNodeId, Tpd, Tree};
use crate::typer::Refusal;
use syntax::names::Names;
use tasty::{AnnotationTree, HeldAnnotation, Kind, SymbolId, Type, TypeId, Universe};

/// The typed tree of an annotation as written, with the types its references have.
#[derive(Clone)]
pub struct HeldTree {
    pub tree: TNodeId,
    /// What each reference of `HeldAnnotation::refs` is in a type that was not mapped.
    pub refs: Vec<TypeId>,
    /// The types the paths among those references have in `tree`'s terms.
    pub in_tree: Vec<TypeId>,
}

impl Tpd {
    /// Returns `parent` annotated with typed annotation `annot`, told from the same type with
    /// another annotation tree unless `annot` is a capture set (dotty's `AnnotatedType` holds the
    /// tree). An annotation of the source typed again, as in a pattern typed against its selector,
    /// gives the same type, which holds the first tree.
    pub fn annotated_by(&mut self, u: &mut Universe, parent: TypeId, annot: TNodeId) -> TypeId {
        let class = self.tpe(annot);
        if u.is_capture_set(class) {
            return u.intern_type(Type::Annotated(parent, class));
        }
        let span = self.span(annot);
        let tree = match span.exists() && !span.is_in_other_source() {
            true => *(self.source_annotations.entry((span.start(), span.end(), class)))
                .or_insert_with(|| u.fresh_annotation_tree()),
            false => u.fresh_annotation_tree(),
        };
        let mut refs = self.argument_refs(u, annot);
        let first = self
            .held_annotations
            .entry(tree)
            .or_insert_with(|| Ok(HeldTree { tree: annot, refs: refs.clone(), in_tree: refs.clone() }));
        if let Ok(first) = first
            && first.refs.len() != refs.len()
        {
            refs = first.refs.clone();
        }
        u.annotated_with_tree(parent, class, tree, &refs)
    }

    /// Returns `parent` annotated with typed annotation `annot` that a macro made, told from the same
    /// type with any other annotation unless `annot` is a capture set.
    pub fn annotated_by_made(&mut self, u: &mut Universe, parent: TypeId, annot: TNodeId) -> TypeId {
        let class = self.tpe(annot);
        if u.is_capture_set(class) {
            return u.intern_type(Type::Annotated(parent, class));
        }

        let tree = u.fresh_annotation_tree();
        let refs = self.argument_refs(u, annot);
        let held = HeldTree { tree: annot, refs: refs.clone(), in_tree: refs.clone() };
        self.set_held_annotation(tree, Ok(held));
        u.annotated_with_tree(parent, class, tree, &refs)
    }

    /// Records `read`, the typed tree read of annotation tree `tree` of a library, or why it was
    /// not read.
    pub fn set_held_annotation(&mut self, tree: AnnotationTree, read: Result<HeldTree, Refusal>) {
        self.held_annotations.insert(tree, read);
    }

    /// The typed tree of annotation tree `tree` as written, `None` for a library's not read yet
    /// and for one typed in another unit.
    pub fn held_tree(&self, tree: AnnotationTree) -> Option<&Result<HeldTree, Refusal>> {
        self.held_annotations.get(&tree)
    }

    /// The typed tree of `annotation`, mapped as its references are; `None` if `map_held` is to
    /// make it first.
    pub fn held_annotation(
        &self,
        u: &Universe,
        annotation: HeldAnnotation,
    ) -> Option<Result<TNodeId, Refusal>> {
        match self.held_annotations.get(&annotation.tree)? {
            Err(refusal) => Some(Err(*refusal)),
            Ok(held) if held.refs == u.types_of(annotation.refs) => Some(Ok(held.tree)),
            Ok(_) => self.mapped_annotations.get(&annotation).copied(),
        }
    }

    /// Makes the typed tree of `annotation`, whose tree as written was typed or read: a copy with
    /// its references mapped as in the type (dotty's `tm.mapOver(tree)`), a refusal for one that
    /// `is_unmappable`.
    pub fn map_held(&mut self, u: &mut Universe, names: &mut Names, annotation: HeldAnnotation) {
        if self.is_unmappable(u, annotation) {
            let refusal = Refusal::gap("a mapped annotation whose argument defines a class");
            self.mapped_annotations.insert(annotation, Err(refusal));
            return;
        }
        let Some(Ok(held)) = self.held_annotations.get(&annotation.tree).cloned() else { return };
        let images = u.types_of(annotation.refs).to_vec();
        let written = held.in_tree.into_iter().zip(images.iter().copied());
        let pairs = written.chain(held.refs.into_iter().zip(images.iter().copied())).collect();
        let defined = self.defined_in(held.tree);
        let mapped = ArgumentMap::mapped(self, u, names, (held.tree, &defined), pairs);
        self.mapped_annotations.insert(annotation, mapped);
    }

    /// Tells whether `annotation` is mapped but its tree defines a class or a type, which
    /// `map_held` does not copy: `@ann(new C { val x = k })`.
    pub fn is_unmappable(&self, u: &Universe, annotation: HeldAnnotation) -> bool {
        let Some(Ok(held)) = self.held_annotations.get(&annotation.tree) else { return false };
        held.refs != u.types_of(annotation.refs)
            && self.exists(held.tree, |t| matches!(self.tree(t), Tree::TypeDef { .. }))
    }

    /// Lists the values, methods and pattern variables that `tree` defines, outermost first.
    fn defined_in(&self, tree: TNodeId) -> Vec<SymbolId> {
        let mut defined = Vec::new();
        self.exists(tree, |t| {
            if matches!(self.tree(t), Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::Bind { .. }) {
                defined.extend(self.sym(t));
            }
            false
        });
        defined
    }

    /// Lists the references in the arguments of annotation `annot` that a type map may map, each
    /// once, in their order: the longest paths through a `this`, a parameter or a local
    /// definition outside `annot`.
    fn argument_refs(&self, u: &Universe, annot: TNodeId) -> Vec<TypeId> {
        let mut refs = Vec::new();
        let mut todo = self.arguments(annot);
        todo.reverse();
        while let Some(t) = todo.pop() {
            let tpe = self.get(t).tpe;
            if let Some(tpe) = tpe.filter(|&t| !matches!(u.ty(t), Type::Method { .. } | Type::Poly { .. })) {
                collect_refs(u, tpe, &mut refs);
            }
            todo.extend(self.children(t).iter().rev());
        }
        let own = self.defined_in(annot);
        refs.retain(|&r| !u.any_part(r, &mut |u, x| u.sym_ref(x).is_some_and(|(_, s)| own.contains(&s))));
        refs
    }

    /// The type and term arguments of annotation `annot` (dotty's `allArguments`).
    fn arguments(&self, annot: TNodeId) -> Vec<TNodeId> {
        match *self.tree(annot) {
            Tree::Apply { fun, args } | Tree::TypeApply { fun, args } => {
                [&self.arguments(fun)[..], self.items(args)].concat()
            }
            Tree::Block { stats, expr } if self.items(stats).is_empty() => self.arguments(expr),
            _ => Vec::new(),
        }
    }
}

/// Adds to `refs` the references of `t` that a type map may map, outermost first.
fn collect_refs(u: &Universe, t: TypeId, refs: &mut Vec<TypeId>) {
    if is_open_path(u, t) {
        if !refs.contains(&t) {
            refs.push(t);
        }
        return;
    }
    for part in u.parts(t) {
        collect_refs(u, part, refs);
    }
}

/// Whether `t` is a path through a `this`, a parameter or a local definition.
fn is_open_path(u: &Universe, t: TypeId) -> bool {
    match *u.ty(t) {
        Type::Sym(_, s) if u.symbol(s).kind == Kind::Package || u.is_static_symbol(s) => false,
        Type::Sym(None, _) | Type::Param(..) | Type::Local(..) => true,
        Type::This(c) => u.sym_ref(c).is_some_and(|(_, c)| !u.is_static_owner(c)),
        Type::Sym(Some(p), _) | Type::TypeRef(p, _) | Type::TermRef(p, _) => is_open_path(u, p),
        _ => false,
    }
}
