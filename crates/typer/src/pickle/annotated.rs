// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreePickler.scala
//! Annotated and refined types and type trees (dotty's `AnnotatedType` case of
//! `pickleNewType`, `Annotated` and `RefinedTypeTree` cases of `pickleTree`).

use super::{Refusal, TreePickler};
use crate::defn::type_ref;
use crate::tpd::{List, TNodeId};
use names::nme;
use syntax::ast::Span;
use tasty::TypeId;
use tasty::tags::{ANNOTATEDtpt, ANNOTATEDtype, APPLY, NEW, REFINEDtpt, SELECTin};

/// The key byte of an annotated type of a tuple's element type a pattern's type tree gave, told
/// from the pattern's type.
const SELECTOR_ELEMENT: u8 = 1;

impl TreePickler<'_> {
    /// Type `annotated`, `parent` annotated with class type `annot`: a capture set as
    /// `retaining`'s, else with the annotation tree it holds (`held_annotation`), else
    /// `new annot()`, at the span the typer gave the type tree's annotation if any; told from the
    /// others by its tree when keyed. `parent` alone if the annotation is omitted
    /// (`is_annotation_omitted`), at the address already recorded for `annotated`, whose key is
    /// `parent`'s; also if its tree is to be read first: the class is then pickled again. The key
    /// of one that refers to parameters depends on the methods open, so it is not kept.
    pub fn annotated(&mut self, annotated: TypeId, parent: TypeId, annot: TypeId) -> Result<(), Refusal> {
        if let Some(pickled) = self.retaining(parent, annot) {
            return pickled;
        }
        self.keyed_by_place |= !self.u.types().annotation_refs(annotated).is_empty();
        if self.is_annotation_omitted(annotated) || self.is_annotation_unread(annotated) {
            return match self.keying {
                true => self.ty(parent, false),
                false => self.new_type(parent, false, self.buf.buf.current_addr()),
            };
        }
        if let Some(tree) = self.held_annotation(annotated)? {
            return self.with_length(ANNOTATEDtype, &mut |p| {
                p.ty(parent, false)?;
                if !p.keying {
                    p.tree(tree)?;
                    p.type_annots.push(tree);
                    return Ok(());
                }
                let key = p.tree_key(tree);
                p.buf.buf.write_bytes(&key.to_le_bytes());
                if p.selector_annots.contains(&tree) {
                    p.byte(SELECTOR_ELEMENT);
                    p.keyed_by_place = true;
                }
                Ok(())
            });
        }
        let own = self.type_tree.filter(|&t| self.tpd.tpe(t) == annotated);
        let span = own.and_then(|t| self.tpd.annotation_span(t));
        self.with_length(ANNOTATEDtype, &mut |p| {
            p.ty(parent, false)?;
            p.new_annotation(annot, span)
        })
    }

    /// Whether class type `class` is capture checking's `caps.internal.inferred` or `declared`.
    pub fn is_inferred_mark(&mut self, class: TypeId) -> bool {
        self.u.is_class_named(class, crate::defn::INFERRED)
            || self.u.is_class_named(class, crate::defn::DECLARED)
    }

    /// `new C()` of class type `class`, an annotation without arguments, through its constructor
    /// of no parameters, at `span` or else at the type tree pickled; told by that position when
    /// keyed. Refuses a generic class, e.g. capture checking's `retains[T]`, whose type arguments
    /// the annotated type does not keep.
    pub fn new_annotation(&mut self, class: TypeId, span: Option<Span>) -> Result<(), Refusal> {
        if let Some(tpt) = self.type_tree.filter(|_| self.keying) {
            let at = span.unwrap_or_else(|| self.tpd.span(tpt));
            self.keyed_by_place = true;
            for offset in [at.start(), at.end(), at.point()] {
                self.buf.buf.write_bytes(&offset.to_le_bytes());
            }
        }
        let c = self.u.class_symbol(class).ok_or("an annotation of no class")?;
        if !self.u.type_params(c).is_empty() {
            return Err("an annotated type of a generic annotation class without its annotation tree".into());
        }
        let ctors = self.u.decls_named(c, nme::CONSTRUCTOR);
        let init = ctors.into_iter().find(|&c| self.u.erased_method(c).0.is_empty());
        let init = init.ok_or("a type annotation without a constructor of no parameters")?;
        let class = type_ref(self.u, c);
        let ids = (u32::MAX - 2 * self.annots.len() as u32, u32::MAX - 2 * self.annots.len() as u32 - 1);
        if let Some(tpt) = self.type_tree.filter(|_| !self.keying) {
            self.annots.push((ids.0, ids.1, span.unwrap_or_else(|| self.tpd.span(tpt))));
            self.buf.register_tree(ids.0);
        }
        self.with_length(APPLY, &mut |p| {
            p.with_length(SELECTin, &mut |p| {
                p.signed_name(init, true)?;
                p.byte(NEW);
                if p.type_tree.is_some() && !p.keying {
                    p.buf.register_tree(ids.1);
                }
                p.ty(class, false)?;
                p.ty(class, false)
            })
        })
    }

    /// Type tree `tpt { refinements }`, the refinements members of a synthetic class whose
    /// references share the tree (dotty's `RefinedTypeTree` case of `pickleTree`).
    pub fn refined_tree(&mut self, tpt: TNodeId, refinements: List) -> Result<(), Refusal> {
        let refinements = self.tpd.items(refinements).to_vec();
        let Some(&first) = refinements.first() else { return self.tree(tpt) };
        let member = self.tpd.sym(first).ok_or("a refinement without a symbol")?;
        let class = self.u.symbol(member).owner.ok_or("a refinement without a class")?;
        self.register_def(class);
        let class_ref = type_ref(self.u, class);
        self.share_here(class_ref)?;
        self.pre_register(&refinements);
        self.with_length(REFINEDtpt, &mut |p| {
            p.tree(tpt)?;
            refinements.iter().try_for_each(|&r| p.tree(r))
        })
    }

    /// Type tree `arg` annotated with constructor call `annot`.
    pub fn annotated_tree(&mut self, arg: TNodeId, annot: TNodeId) -> Result<(), Refusal> {
        self.with_length(ANNOTATEDtpt, &mut |p| {
            p.tree(arg)?;
            p.tree(annot)
        })
    }
}
