// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala
//   compiler/src/dotty/tools/dotc/core/Annotations.scala

use super::{Typer, experimental_annotation, prepend_annotation};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::constant::Constant;
use tasty::defn::EXPERIMENTAL;

/// Puts a copy of the first `@experimental` of each class of `root` first among the annotations
/// of its companion object's value and module class (dotty's `annotateExperimentalCompanion`).
pub fn experimental_companions(t: &mut Typer, root: TNodeId) {
    for tree in t.tpd.subtrees(root) {
        if !matches!(t.tpd.tree(tree), T::ValDef { .. } | T::TypeDef { .. }) {
            continue;
        }
        let Some(s) = t.tpd.sym(tree) else { continue };
        let module_class = if t.u.is_module(s) { t.u.module_class(s) } else { Some(s) };
        let Some(m) = module_class.filter(|&m| t.u.is_module_class(m)) else { continue };
        let Some(class) = t.u.companion_class(m) else { continue };
        let Some(annot) = experimental_annotation(t, class) else { continue };
        let message = annotation_message(t, annot);
        let span = t.tpd.span(annot);
        prepend_annotation(t, s, EXPERIMENTAL, &message, span);
    }
}

/// The text of the string argument of annotation `annot`, empty if it has none (dotty's
/// `ExperimentalAnnotation.unapply`).
fn annotation_message(t: &Typer, annot: TNodeId) -> String {
    let T::Apply { args, .. } = *t.tpd.tree(annot) else { return String::new() };
    let first = t.tpd.items(args).first().map(|&a| t.tpd.tree(a));
    match first {
        Some(T::Literal { value: Constant::String(s) }) => String::from_utf16_lossy(s),
        _ => String::new(),
    }
}
