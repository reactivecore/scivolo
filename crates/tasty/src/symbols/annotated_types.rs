//! Annotated types with the annotation tree dotty's `AnnotatedType` holds.

use super::Universe;
use crate::NodeId;
use crate::types::{AnnotationTree, Binder, Type, TypeId};

impl Universe {
    /// Makes the identity of an annotation tree typed from source, different from every other.
    pub fn fresh_annotation_tree(&mut self) -> AnnotationTree {
        let Binder(file, n) = self.fresh_binder();
        AnnotationTree { file, node: NodeId(n) }
    }

    /// Returns `parent` annotated with class type `annot` and annotation tree `tree`, told from the
    /// same type with another tree.
    pub fn annotated_with_tree(&mut self, parent: TypeId, annot: TypeId, tree: AnnotationTree) -> TypeId {
        self.types.annotated_with_tree(Type::Annotated(parent, annot), tree)
    }

    /// Returns `to`, annotated type `from` with its parent mapped, with `from`'s annotation tree.
    pub fn carry_annotation_tree(&mut self, from: TypeId, to: TypeId) -> TypeId {
        self.types.carry_annotation_tree(from, to)
    }

    /// Returns annotated type `t` with `parent` as its parent, its annotation and annotation tree
    /// kept (dotty's `AnnotatedType.derivedAnnotatedType`); `parent` itself for another `t`.
    pub fn derived_annotated(&mut self, t: TypeId, parent: TypeId) -> TypeId {
        match *self.types.get(t) {
            Type::Annotated(old, _) if old == parent => t,
            Type::Annotated(_, annot) => {
                let annotated = self.types.intern(Type::Annotated(parent, annot));
                self.types.carry_annotation_tree(t, annotated)
            }
            _ => parent,
        }
    }
}
