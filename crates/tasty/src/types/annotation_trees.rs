//! The annotation trees of annotated types, which dotty's `AnnotatedType` keeps: an annotated type
//! with a tree is told from the same type with another tree or none.

use super::{Type, TypeId, TypeList, Types};
use crate::shared::Layer;
use crate::{FileId, NodeId};
use rustc_hash::FxHashMap;

/// The annotation term of an annotated type in a TASTy file.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct AnnotationTree {
    pub file: FileId,
    pub node: NodeId,
}

/// The annotation an annotated type holds: its tree as written and what the tree's references
/// stand for in the type, `k` and `T` of `Int @ann[T](k)`, one type for each in the tree's order.
/// Mapping the type maps them (dotty's `Annotation.mapWith` maps the tree).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct HeldAnnotation {
    pub tree: AnnotationTree,
    pub refs: TypeList,
}

/// The annotated types that carry an annotation tree, by type and annotation (ADR 0147: a layer of
/// a table shared with forks).
#[derive(Clone, Default)]
pub struct AnnotationTrees {
    held: FxHashMap<TypeId, HeldAnnotation>,
    ids: FxHashMap<(Type, HeldAnnotation), TypeId>,
}

impl Layer for AnnotationTrees {
    fn count(&self) -> u32 {
        0
    }

    fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    fn absorb(&mut self, above: Self) {
        self.held.extend(above.held);
        self.ids.extend(above.ids);
    }
}

impl Types {
    /// Returns the id of annotated type `t` holding `annotation`: one id per type and annotation,
    /// other than `t`'s without a tree, as dotty's `AnnotatedType.eql` compares annotations by
    /// identity.
    pub fn annotated_with(&mut self, t: Type, annotation: HeldAnnotation) -> TypeId {
        let key = (t, annotation);
        if let Some(id) = self.annotation_trees.find(|layer, _| layer.ids.get(&key).copied()) {
            return id;
        }
        let id = self.push_unshared(t);
        let top = self.annotation_trees.top();
        top.ids.insert(key, id);
        top.held.insert(id, annotation);
        id
    }

    /// Returns `to`, a type mapped from annotated type `from`, with `from`'s annotation if it holds
    /// one (dotty's `derivedAnnotatedType` keeping the annotation).
    pub fn carry_annotation(&mut self, from: TypeId, to: TypeId) -> TypeId {
        match self.held_annotation(from) {
            Some(held) if from != to && matches!(self.get(to), Type::Annotated(..)) => {
                self.annotated_with(*self.get(to), held)
            }
            _ => to,
        }
    }

    /// Returns the annotation annotated type `annotated` holds, `None` if it was made without a
    /// tree.
    pub fn held_annotation(&self, annotated: TypeId) -> Option<HeldAnnotation> {
        self.annotation_trees.find(|layer, _| layer.held.get(&annotated).copied())
    }

    /// The references of the annotation annotated type `annotated` holds.
    pub fn annotation_refs(&self, annotated: TypeId) -> &[TypeId] {
        self.held_annotation(annotated).map_or(&[], |held| self.types_of(held.refs))
    }
}
