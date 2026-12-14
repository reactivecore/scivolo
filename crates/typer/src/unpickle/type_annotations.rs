// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//! The annotation trees of a library's annotated types (dotty's `ANNOTATEDtype` case of
//! `readType`), read without positions.

use super::{Refusal, Unpickler, define_specials};
use crate::tpd::{HeldTree, Tpd};
use syntax::ast::Span;
use syntax::names::Names;
use tasty::tags::*;
use tasty::{AnnotationTree, Ast, HeldAnnotation, NodeId, Universe, reference_nodes};

/// Makes the typed tree of `annotation`, which an annotated type pickled holds: a library's tree
/// read first, the tree mapped as its references are. None for a tree typed in another unit.
pub fn read_annotation(u: &mut Universe, tpd: &mut Tpd, names: &mut Names, annotation: HeldAnnotation) {
    if tpd.held_tree(annotation.tree).is_none() {
        if annotation.tree.file == Universe::FRESH_BINDERS {
            return;
        }
        let read = type_annotation(u, tpd, names, annotation.tree);
        tpd.set_held_annotation(annotation.tree, read.map_err(crate::typer::Refusal::gap));
    }
    tpd.map_held(u, names, annotation);
}

/// Reads annotation tree `tree` of a library's annotated type into a typed tree without
/// positions, as dotty's pickler finds none for it, with the types of its references. Refuses
/// trees of other than constructor calls, constants, references, selections and type trees.
fn type_annotation(
    u: &mut Universe,
    tpd: &mut Tpd,
    names: &mut Names,
    tree: AnnotationTree,
) -> Result<HeldTree, Refusal> {
    if u.body_info(tree.file).is_err() {
        return Err("a library annotation of an unreadable TASTy file");
    }
    if !is_read(u.file(tree.file).0, tree.node) {
        return Err("a library type annotation with an argument of another kind");
    }
    define_specials(u)?;
    let owner = u.package("scala").ok_or("a library without package scala")?;
    let nodes = reference_nodes(u.file(tree.file).0, tree.node);
    let mut unpickler =
        Unpickler { u, tpd, names, file: tree.file, meth: owner, owner, holes: None, stubs: None, level: 0 };
    let read = unpickler.term(tree.node)?;
    let refs: Vec<_> = nodes.into_iter().map(|r| unpickler.u.type_at(tree.file, r)).collect();
    let in_tree = refs.iter().map(|&r| unpickler.resolved(r)).collect();
    let mut todo = vec![read];
    while let Some(t) = todo.pop() {
        tpd.get_mut(t).span = Span::NONE;
        todo.extend(tpd.children(t));
    }
    Ok(HeldTree { tree: read, refs, in_tree })
}

/// Whether the tree at `id` is of the tags `type_annotation` reads.
fn is_read(ast: &Ast, id: NodeId) -> bool {
    let id = ast.deref(id);
    let read = matches!(
        ast.tag(id),
        APPLY
            | TYPEAPPLY
            | NAMEDARG
            | TYPED
            | REPEATED
            | NEW
            | IDENT
            | SELECT
            | SELECTin
            | IDENTtpt
            | SELECTtpt
            | APPLIEDtpt
            | APPLIEDtype
            | TYPEREF
            | TERMREF
            | TYPEREFin
            | TERMREFin
            | TYPEREFpkg
            | TERMREFpkg
            | TYPEREFsymbol
            | TERMREFsymbol
            | TYPEREFdirect
            | TERMREFdirect
            | PARAMtype
            | THIS
            | QUALTHIS
            | UNITconst
            | FALSEconst
            | TRUEconst
            | NULLconst
            | BYTEconst
            | SHORTconst
            | CHARconst
            | INTconst
            | LONGconst
            | FLOATconst
            | DOUBLEconst
            | STRINGconst
            | CLASSconst
    );
    read && ast.kids(id).iter().all(|&k| is_read(ast, k))
}
