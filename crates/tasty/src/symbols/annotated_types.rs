// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Annotations.scala
//! Annotated types with the annotation tree dotty's `AnnotatedType` holds.

use super::Universe;
use crate::approx::Approx;
use crate::types::{AnnotationTree, Binder, HeldAnnotation, Type, TypeId};
use crate::{NOTHING, NodeId};

impl Universe {
    /// Makes the identity of an annotation tree typed from source, different from every other.
    pub fn fresh_annotation_tree(&mut self) -> AnnotationTree {
        let Binder(file, n) = self.fresh_binder();
        AnnotationTree { file, node: NodeId(n) }
    }

    /// Returns `parent` annotated with class type `annot` and annotation tree `tree`, which refers
    /// to `refs`, told from the same type with another tree or other references.
    pub fn annotated_with_tree(
        &mut self,
        parent: TypeId,
        annot: TypeId,
        tree: AnnotationTree,
        refs: &[TypeId],
    ) -> TypeId {
        let refs = self.types.intern_types(refs);
        self.types.annotated_with(Type::Annotated(parent, annot), HeldAnnotation { tree, refs })
    }

    /// Returns `to`, annotated type `from` with its parent mapped, with `from`'s annotation.
    pub fn carry_annotation(&mut self, from: TypeId, to: TypeId) -> TypeId {
        self.types.carry_annotation(from, to)
    }

    /// Returns annotated type `t` with `parent` as its parent, its annotation kept (dotty's
    /// `AnnotatedType.derivedAnnotatedType`); `parent` itself for another `t`.
    pub fn derived_annotated(&mut self, t: TypeId, parent: TypeId) -> TypeId {
        match *self.types.get(t) {
            Type::Annotated(old, _) if old == parent => t,
            Type::Annotated(_, annot) => {
                let annotated = self.types.intern(Type::Annotated(parent, annot));
                self.types.carry_annotation(t, annotated)
            }
            _ => parent,
        }
    }

    /// Lists what a type map maps of the annotation of annotated type `t`: its class type and the
    /// references of its tree, nothing if it holds no tree or one without references.
    pub fn mapped_annotation_parts(&self, t: TypeId) -> Vec<TypeId> {
        match (self.types.get(t), self.types.annotation_refs(t)) {
            (_, []) => Vec::new(),
            (&Type::Annotated(_, class), refs) => [&[class], refs].concat(),
            _ => Vec::new(),
        }
    }

    /// Returns annotated type `t` with `parent` as its parent and `parts` as its
    /// `mapped_annotation_parts` (dotty's `Annotation.mapWith`).
    pub fn with_annotation_parts(&mut self, t: TypeId, parent: TypeId, parts: &[TypeId]) -> TypeId {
        match (parts, self.types.held_annotation(t)) {
            (&[class, ref refs @ ..], Some(held)) if refs != self.types.annotation_refs(t) => {
                self.annotated_with_tree(parent, class, held.tree, refs)
            }
            _ => self.derived_annotated(t, parent),
        }
    }

    /// Returns annotated type `t` with its parent approximated as `parent` and its
    /// `mapped_annotation_parts` as `parts`: without the annotation if one of them is a range,
    /// `Nothing` as it is (dotty's `mapWith` giving `EmptyAnnotation`).
    pub fn approx_annotation(&mut self, t: TypeId, parent: Approx, parts: &[Approx], v: i8) -> Approx {
        if parent == Approx::Exact(NOTHING) {
            return parent;
        }
        let exact = |p: &Approx| match *p {
            Approx::Exact(x) => Some(x),
            Approx::Range(..) => None,
        };
        let Some(parts) = parts.iter().map(exact).collect::<Option<Vec<_>>>() else { return parent };
        crate::approx::derived(self, &[parent], &[], v, &mut |u, p| u.with_annotation_parts(t, p[0], &parts))
    }
}
