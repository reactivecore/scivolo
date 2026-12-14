//! The annotation tree an annotated type is pickled with (dotty's `AnnotatedType.annot.tree`).

use super::{Refusal, TreePickler};
use crate::tpd::{TNodeId, Tree};
use tasty::tags::INLINE;
use tasty::{Kind, Symbol, TypeId, Universe};

/// Why a type is not pickled before the annotation tree it needs is read and mapped.
pub const UNREAD_ANNOTATION: Refusal = Refusal::gap("an annotation tree not read");

impl TreePickler<'_> {
    /// The annotation tree annotated type `annotated` is pickled with: that of the type tree that
    /// gives it (`tpt_annotation`), else the one it holds, typed from source or read from a
    /// library, mapped as the type was (dotty's `Annotation.mapWith`); `None` if it was made
    /// without one. Refuses one typed in another unit, and one that still refers to a type
    /// parameter outside its definition or to a definition of an inline method in its expansion.
    pub fn held_annotation(&mut self, annotated: TypeId) -> Result<Option<TNodeId>, Refusal> {
        if let Some(tree) = self.tpt_annotation(annotated) {
            self.keyed_by_tpt |= self.keying;
            return Ok(Some(tree));
        }
        let Some(held) = self.u.types().held_annotation(annotated) else { return Ok(None) };
        let typed = held.tree.file == Universe::FRESH_BINDERS;
        let tree = match self.tpd.held_annotation(self.u, held) {
            Some(read) => read?,
            None if typed => return Err("an annotated type whose annotation tree another unit gives".into()),
            None => return Err(UNREAD_ANNOTATION),
        };
        if self.accessor_seen.is_none() && self.any_type_in(tree, &|x| self.is_outer_type_param(x)) {
            return Err("an annotation tree that refers to a type parameter outside its definition".into());
        }
        if self.any_type_in(tree, &|x| self.is_expanded_local(x)) {
            return Err("an annotation tree that refers to a definition of an expanded inline method".into());
        }
        Ok(Some(tree))
    }

    /// Tells whether the annotation tree `annotated` is pickled with is a library's not read yet or
    /// one not mapped yet, and records it in `unread`.
    pub fn is_annotation_unread(&mut self, annotated: TypeId) -> bool {
        let Some(held) = self.u.types().held_annotation(annotated) else { return false };
        let typed_elsewhere =
            held.tree.file == Universe::FRESH_BINDERS && self.tpd.held_tree(held.tree).is_none();
        let unread = !typed_elsewhere
            && self.tpd.held_annotation(self.u, held).is_none()
            && self.tpt_annotation(annotated).is_none();
        if unread && !self.unread.contains(&held) {
            self.unread.push(held);
        }
        unread
    }

    /// Tells whether `annotated` is pickled without its annotation: its tree refers to a parameter
    /// or local value of a method outside the method, as in the type of `val f = m` for
    /// `def m(a: Int, b: Int @ann(a)): Int`, or is not mapped with its type (`is_unmappable`).
    pub fn is_annotation_omitted(&self, annotated: TypeId) -> bool {
        let Some(held) = self.u.types().held_annotation(annotated) else { return false };
        let escapes = |&r: &TypeId| self.u.any_part(r, &mut |_, x| self.is_outer_local(x));
        self.file.is_some()
            && self.tpt_annotation(annotated).is_none()
            && (self.u.types_of(held.refs).iter().any(escapes) || self.tpd.is_unmappable(self.u, held))
    }

    /// The annotation tree of the type tree pickled, else of the innermost enclosing pattern's
    /// type trees, that gives type `annotated`: in an inline expansion the tree mapped with it.
    pub fn tpt_annotation(&self, annotated: TypeId) -> Option<TNodeId> {
        let gives =
            |tpt: TNodeId| if self.tpd.tpe(tpt) == annotated { self.annotation_of(tpt) } else { None };
        let in_patterns = || self.typed_tpts.iter().rev().flat_map(|tpts| tpts.iter().rev().copied());
        self.type_tree.and_then(gives).or_else(|| in_patterns().find_map(gives))
    }

    /// The annotation tree of type tree `tpt`, if an annotated expression or type gave its type.
    pub fn annotation_of(&self, tpt: TNodeId) -> Option<TNodeId> {
        match *self.tpd.tree(tpt) {
            Tree::Annotated { annot, .. } => Some(annot),
            _ => self.tpd.tpt_annotation(tpt),
        }
    }

    /// Tells whether a part of the type of `tree` or of a tree under it satisfies `p`.
    fn any_type_in(&self, tree: TNodeId, p: &dyn Fn(TypeId) -> bool) -> bool {
        self.tpd.exists(tree, |t| self.tpd.get(t).tpe.is_some_and(|x| self.u.any_part(x, &mut |_, x| p(x))))
    }

    /// Tells whether `t` refers to a type parameter of a class or method whose definition does not
    /// enclose the tree pickled.
    fn is_outer_type_param(&self, t: TypeId) -> bool {
        self.u.sym_ref(t).is_some_and(|(_, s)| {
            let symbol = self.u.symbol(s);
            symbol.kind == Kind::TypeParam && symbol.owner.is_some_and(|o| !self.open_defs.contains(&o))
        })
    }

    /// Tells whether `t` refers to a value parameter or a local definition of a method, not a
    /// constructor, or of a value, whose definition does not enclose the tree pickled.
    fn is_outer_local(&self, t: TypeId) -> bool {
        let Some((None, s)) = self.u.sym_ref(t) else { return false };
        let Symbol { kind, owner: Some(owner), .. } = *self.u.symbol(s) else { return false };
        let local = kind.is_term() && self.u.symbol(owner).kind.is_term();
        local && !self.u.is_constructor(owner) && !self.open_defs.contains(&owner)
    }

    /// Tells whether `t` refers to a parameter or local definition of an inline method whose
    /// definition does not enclose the tree pickled.
    fn is_expanded_local(&self, t: TypeId) -> bool {
        let Some((None, s)) = self.u.sym_ref(t) else { return false };
        let owners = std::iter::successors(self.u.symbol(s).owner, |&o| self.u.symbol(o).owner);
        (owners.take_while(|&o| !self.u.is_class(o)))
            .any(|o| self.u.symbol(o).flags.has(INLINE) && !self.open_defs.contains(&o))
    }
}
