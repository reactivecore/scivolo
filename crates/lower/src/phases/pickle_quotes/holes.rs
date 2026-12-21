// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/PickleQuotes.scala
//   compiler/src/dotty/tools/dotc/transform/Splicing.scala
//   compiler/src/dotty/tools/dotc/ast/Positioned.scala
//! A quote's term holes: its splices without captured references, also in its definitions'
//! annotations.

use super::{QUOTE, SPLICE, splicing, staged};
use crate::phases::{literals::is_wildcard, walk::children, walk::subtrees};
use crate::{Lower, Result, unsupported};
use rustc_hash::FxHashSet;
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};
use typer::unpickle::QuoteHole;

/// The holes of a quote and, by index, the contents of their splices with the parameters their
/// hole's arguments bind.
pub struct Holes {
    pub holes: Vec<QuoteHole>,
    pub contents: Vec<(TNodeId, Vec<SymbolId>)>,
}

/// Makes each splice of quote body `body` in `owner`, also in the annotations of its
/// definitions, an `Inlined` tree around a hole (dotty's `Splicing` and `extractHolesContents`);
/// refuses nested quotes and the captured references `splicing` leaves.
pub fn extract(l: &mut Lower, body: TNodeId, owner: SymbolId) -> Result<Holes> {
    let (mut splices, mut defined, mut refs) = (Vec::new(), FxHashSet::default(), Vec::new());
    let mut todo = vec![body];
    while let Some(t) = todo.pop() {
        if staged(l, t, QUOTE).is_some() || matches!(l.tpd.tree(t), Tree::QuotePattern { .. }) {
            return unsupported(l.tpd.span(t), "nested quotes");
        }
        if let Some((content, _)) = staged(l, t, SPLICE) {
            splices.push((t, content));
            continue;
        }
        match l.tpd.tree(t) {
            Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. } | Tree::Bind { .. } => {
                defined.extend(l.tpd.sym(t));
                todo.extend(l.tpd.sym(t).and_then(|s| l.tpd.quote_annotations(s)).unwrap_or_default());
            }
            Tree::Ident { .. } if is_wildcard(l, t) => {}
            Tree::Ident { .. } | Tree::This { .. } => refs.extend(l.tpd.sym(t).map(|s| (t, s))),
            _ => {}
        }
        todo.extend(children(l.tpd, t).into_iter().rev());
    }
    for (t, s) in refs {
        if !defined.contains(&s) && l.u.is_local(s) {
            return unsupported(l.tpd.span(t), "captured reference in a quote");
        }
    }
    let mut holes = Holes { holes: Vec::new(), contents: Vec::new() };
    for (index, (splice, content)) in splices.into_iter().enumerate() {
        let captures = splicing::capture(l, content, &defined, owner);
        if let Some(t) = captures.untranslated {
            return unsupported(l.tpd.span(t), "inferred types referring to a type of an outer quote");
        }
        place_args(l, &captures.args, content);
        if let Some(&c) =
            subtrees(l.tpd, content).iter().find(|&&c| l.tpd.sym(c).is_some_and(|s| defined.contains(&s)))
        {
            return unsupported(l.tpd.span(c), "captured reference in a quote");
        }
        let tpe = l.tpd.get(splice).tpe;
        let span = l.tpd.span(content).to_synthetic();
        let node = l.tpd.node(Tree::TypeTree { inferred: false }, span, tpe, None);
        let bindings = l.tpd.list(&[]);
        let s = l.tpd.get_mut(splice);
        (s.tree, s.sym, s.span) = (Tree::Inlined { call: None, bindings, expansion: node }, None, span);
        holes.holes.push(QuoteHole { node, index: index as u32, args: captures.args });
        holes.contents.push((content, captures.params));
    }
    Ok(holes)
}

/// Spans each argument without a span at the end of the spans before it, the first ones at the
/// start of all spans and `content`'s (dotty's `Positioned.envelope` of a `Hole`).
fn place_args(l: &mut Lower, args: &[TNodeId], content: TNodeId) {
    let own = |s: Span| s.exists() && !s.is_in_other_source();
    let spans = args.iter().chain([&content]).map(|&a| l.tpd.span(a)).filter(|&s| own(s));
    let Some(mut covered) = spans.reduce(Span::union).map(Span::start_pos) else { return };
    for &a in args {
        match l.tpd.span(a) {
            s if own(s) => covered = covered.union(s),
            s if s.exists() => {}
            _ => l.tpd.get_mut(a).span = covered.end_pos(),
        }
    }
}
