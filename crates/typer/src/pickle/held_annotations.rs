//! The annotation tree an annotated type is pickled with (dotty's `AnnotatedType.annot.tree`).

use super::{Refusal, TreePickler};
use crate::tpd::{TNodeId, Tree};
use tasty::tags::INLINE;
use tasty::{Kind, Type, TypeId, Universe};

/// Why a type is not pickled before the library annotation tree it needs is read.
pub const UNREAD_ANNOTATION: Refusal = Refusal::gap("a library annotation tree not read");

impl TreePickler<'_> {
    /// The annotation tree annotated type `annotated` is pickled with: that of the type tree that
    /// gives it (`tpt_annotation`), else the one it holds, typed from source or read from a
    /// library; `None` if it was made without one. Refuses a library's tree not read yet, which
    /// `pickle_file` and `pickle_positioned_quote` read first, one typed in another unit, and one
    /// typed from source where the type was mapped and the tree was not (dotty's
    /// `Annotation.mapWith`): `@tg[A]` outside the definition of type parameter `A`, a tree that
    /// refers to the definitions of an inline method in its expansion, and in a super accessor one
    /// that refers to its member's type parameters.
    pub fn held_annotation(&mut self, annotated: TypeId) -> Result<Option<TNodeId>, Refusal> {
        if let Some(tree) = self.tpt_annotation(annotated) {
            self.keyed_by_tpt |= self.keying;
            return Ok(Some(tree));
        }
        let Some(held) = self.u.types().annotation_tree(annotated) else { return Ok(None) };
        let typed = held.file == Universe::FRESH_BINDERS;
        let tree = match self.tpd.held_annotation(held) {
            Some(read) => read?,
            None if typed => return Err("an annotated type whose annotation tree another unit gives".into()),
            None => {
                self.unread = Some(held);
                return Err(UNREAD_ANNOTATION);
            }
        };
        if !typed {
            return Ok(Some(tree));
        }

        let in_accessor = self.accessor_seen.is_some();
        if in_accessor && self.any_type_in(tree, &|x| self.is_method_type_param(x)) {
            return Err(
                "a super accessor's annotation tree that refers to its method's type parameters".into()
            );
        }
        if !in_accessor && self.any_type_in(tree, &|x| self.is_outer_type_param(x)) {
            return Err("an annotation tree that refers to a type parameter outside its definition".into());
        }
        if self.any_type_in(tree, &|x| self.is_expanded_local(x)) {
            return Err("an annotation tree that refers to a definition of an expanded inline method".into());
        }
        Ok(Some(tree))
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

    /// Tells whether `t` refers to a type parameter of a method.
    fn is_method_type_param(&self, t: TypeId) -> bool {
        let of_method = |s| {
            let symbol = self.u.symbol(s);
            symbol.kind == Kind::TypeParam && !symbol.owner.is_some_and(|o| self.u.is_class(o))
        };
        matches!(self.u.ty(t), Type::Param(..)) || self.u.sym_ref(t).is_some_and(|(_, s)| of_method(s))
    }

    /// Tells whether `t` refers to a type parameter of a class or method whose definition does not
    /// enclose the tree pickled.
    fn is_outer_type_param(&self, t: TypeId) -> bool {
        self.u.sym_ref(t).is_some_and(|(_, s)| {
            let symbol = self.u.symbol(s);
            symbol.kind == Kind::TypeParam && symbol.owner.is_some_and(|o| !self.open_defs.contains(&o))
        })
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
