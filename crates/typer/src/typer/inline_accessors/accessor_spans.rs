// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/Positioned.scala
//   compiler/src/dotty/tools/dotc/transform/AccessProxies.scala
//! Where inline accessors are defined (dotty's `accessed.span` of `accessorDef`).

use super::super::Typer;
use syntax::ast::{Span, Tree};
use tasty::SymbolId;

/// Determines where the accessors of `accessed` in class `host` are defined: at its definition's
/// point, an offset in its source file taken in `host`'s (dotty's `accessed.span`); for a loaded
/// member, which has no span, at the end of `host`'s template as its envelope places them
/// (dotty's `Positioned.envelope`); else at the point of `span`, the reference that needs them.
/// An offset past the end of `host`'s file, which dotty places on its last line, is its end.
pub fn accessor_span(t: &Typer<'_>, host: SymbolId, accessed: SymbolId, span: Span) -> Span {
    let Some(&d) = t.syms.def_trees.get(&accessed) else {
        return template_end(t, host).unwrap_or(Span::at(span.point()));
    };
    let point = t.ast.span(d).point();
    let Some(&host_def) = t.syms.def_trees.get(&host) else { return Span::at(point) };
    let start = |file: usize| file.checked_sub(1).map_or(0, |i| t.files.starts[i]);
    let (from, to) = (t.file_of(Span::at(point)), t.file_of(t.ast.span(host_def)));
    let offset = point - start(from) + start(to);
    Span::at(t.files.starts.get(to).map_or(offset, |&next| offset.min(next - 1)))
}

/// The end of the union of the spans of the parts of `host`'s template, if it has one.
fn template_end(t: &Typer<'_>, host: SymbolId) -> Option<Span> {
    let &def = t.syms.def_trees.get(&host)?;
    let Tree::TypeDef { rhs, .. } = *t.ast.tree(def) else { return None };
    let Tree::Template { constr, parents_or_derived, self_, body, .. } = *t.ast.tree(rhs) else {
        return None;
    };
    let parts = t.ast.items(parents_or_derived).iter().chain(self_.as_ref()).chain(t.ast.items(body));
    let span = parts.fold(t.ast.span(constr), |s, &n| s.union(t.ast.span(n)));
    span.exists().then(|| span.end_pos())
}
