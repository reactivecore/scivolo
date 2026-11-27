// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala

use crate::Typer;
use crate::tpd::{TNodeId, Tree};
use tasty::Kind;
use tasty::tags::INLINE;

/// Determines whether typed file tree `f` refers to an inline definition outside an inline method
/// and outside the calls of the inline expansions typing made, so that dotty's `Inlining` phase
/// runs on its unit (dotty's `PostTyper.registerNeedsInlining`).
pub fn needs_inlining(typer: &Typer, f: TNodeId) -> bool {
    let (tpd, u) = (&typer.tpd, &*typer.u);
    let mut todo = vec![f];
    while let Some(t) = todo.pop() {
        let sym = tpd.sym(t).filter(|&s| u.symbol(s).flags.has(INLINE));
        match *tpd.tree(t) {
            Tree::DefDef { .. } if sym.is_some_and(|s| u.symbol(s).kind == Kind::Def) => continue,
            Tree::Ident { .. } | Tree::Select { .. } | Tree::TypeApply { .. } if sym.is_some() => {
                return true;
            }
            Tree::Inlined { call: Some(call), .. } => {
                todo.extend(tpd.children(t).iter().filter(|&&c| c != call));
                continue;
            }
            _ => {}
        }
        todo.extend(tpd.children(t).iter());
    }
    false
}
