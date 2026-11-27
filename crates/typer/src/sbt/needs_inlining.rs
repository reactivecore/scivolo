// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PostTyper.scala

use crate::Typer;
use crate::tpd::{TNodeId, Tree};
use tasty::defn::MACRO_ANNOTATION;
use tasty::tags::INLINE;
use tasty::{Kind, SymbolId, Universe};

/// Determines whether dotty's `Inlining` phase runs on the unit of typed file tree `f`
/// (dotty's `PostTyper.registerNeedsInlining` and `registerIfHasMacroAnnotations`).
///
/// It does where, outside an inline method, a definition carries a macro annotation, or a term
/// refers to an inline definition: an inline `val`, method or parameter, also in the
/// expansions typing made but not in their calls. The body of an inline method outside its
/// nested definitions counts, as dotty checks its body annotation in the context around it.
pub fn needs_inlining(typer: &mut Typer, f: TNodeId) -> bool {
    let (tpd, u) = (&typer.tpd, &mut *typer.u);
    let base = u.class_ref(MACRO_ANNOTATION);
    let base = u.sym_of(base);
    let mut todo = vec![(f, false)];
    while let Some((t, in_inline)) = todo.pop() {
        let sym = tpd.sym(t);
        let mut inner = in_inline;
        match (tpd.tree(t), sym) {
            (Tree::Ident { .. } | Tree::Select { .. } | Tree::TypeApply { .. }, Some(s))
                if !in_inline && u.symbol(s).flags.has(INLINE) =>
            {
                return true;
            }
            (&Tree::Inlined { call: Some(call), .. }, _) => {
                todo.extend(tpd.children(t).iter().filter(|&&c| c != call).map(|&c| (c, in_inline)));
                continue;
            }
            (Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. }, Some(s)) => {
                if !in_inline && base.is_some_and(|b| has_annotation(u, s, b)) {
                    return true;
                }
                if let Tree::DefDef { rhs: Some(rhs), .. } = *tpd.tree(t)
                    && !in_inline
                    && is_inline_method(u, s)
                {
                    todo.push((rhs, false));
                }
                inner = within_inline_method(u, s);
            }
            _ => {}
        }
        todo.extend(tpd.children(t).iter().map(|&c| (c, inner)));
    }
    false
}

/// Whether definition `s` carries an annotation whose class derives from `base`.
fn has_annotation(u: &mut Universe, s: SymbolId, base: SymbolId) -> bool {
    u.annotations(s).to_vec().into_iter().any(|c| u.derives_from(c, base))
}

fn is_inline_method(u: &Universe, s: SymbolId) -> bool {
    u.symbol(s).kind == Kind::Def && u.symbol(s).flags.has(INLINE)
}

/// Whether symbol `s` or one of its owners is an inline method (dotty's `inInlineMethod` in the
/// context owned by `s`).
fn within_inline_method(u: &Universe, s: SymbolId) -> bool {
    std::iter::successors(Some(s), |&o| u.symbol(o).owner).any(|o| is_inline_method(u, o))
}
