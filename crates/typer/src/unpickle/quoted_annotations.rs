// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//! The annotations of the definitions in quotes read from TASTy.

use super::Unpickler;
use super::quotes::QuoteHole;
use crate::tpd::{TNodeId, Tpd, Tree as T};
use tasty::defn::MACRO_ANNOTATION;
use tasty::tags::ANNOTATION;
use tasty::{NodeId, SymbolId};

/// The annotations of the definitions in quotes: those to read once their quote is, by the
/// quote's level, and the trees read for a pickled quote.
#[derive(Default)]
pub struct QuotedAnnotations {
    pending: Vec<(i32, SymbolId, Vec<NodeId>)>,
    pub read: Vec<(SymbolId, Vec<TNodeId>)>,
}

impl Unpickler<'_> {
    /// Records the annotation classes of modifiers `mods` on `s`: all on a definition in a pickled
    /// quote; the macro annotations on a local definition and on one in a quote of a file, which
    /// the inlining expands, the latter with its tree. Keeps the annotations of a definition in a
    /// quote for `read_quote_annotations` (dotty's `readAnnot`, whose trees are lazy).
    pub fn annotate_quoted(&mut self, s: SymbolId, mods: &[NodeId]) {
        let local = self.u.symbol(s).owner.is_some_and(|o| !self.u.is_class(o));
        let in_quote = self.holes.is_none() && self.level > 0;
        if self.holes.is_none() && !local && !in_quote {
            return;
        }
        let base = self.u.class_ref(MACRO_ANNOTATION);
        let base = self.u.class_symbol(base);
        let annotations: Vec<NodeId> = mods.iter().copied().filter(|&m| self.tag(m) == ANNOTATION).collect();
        for &m in &annotations {
            let tpe = self.ty(self.kids(m)[0]);
            let Some(c) = self.u.class_symbol(tpe) else { continue };
            let is_macro = base.is_some_and(|b| self.u.derives_from(c, b));
            if self.holes.is_some() || is_macro {
                self.u.annotate(s, c);
            }
            if in_quote
                && is_macro
                && let Ok(tree) = self.term(self.kids(m)[1])
            {
                self.tpd.annotate(s, tree);
            }
        }
        if (in_quote || self.holes.is_some()) && !annotations.is_empty() {
            self.quoted.pending.push((self.level, s, annotations));
        }
    }

    /// Reads the annotation trees `annotate_quoted` kept at this level or deeper, once the quote's
    /// definitions are all entered, at the quote's level: in a quote of a file for its pickle, in
    /// a pickled quote for the `Quote` read. A definition with an annotation not read keeps
    /// none.
    pub fn read_quote_annotations(&mut self) {
        let level = self.level;
        let at = self.quoted.pending.iter().position(|&(l, _, _)| l >= level);
        let pending = self.quoted.pending.split_off(at.unwrap_or(self.quoted.pending.len()));
        for (_, s, annotations) in pending {
            let owner = self.u.symbol(s).owner.unwrap_or(self.owner);
            let outer = std::mem::replace(&mut self.owner, owner);
            let trees: Option<Vec<TNodeId>> =
                annotations.iter().map(|&m| self.term(self.kids(m)[1]).ok()).collect();
            self.owner = outer;
            let Some(trees) = trees else { continue };
            if self.holes.is_some() {
                self.quoted.read.push((s, trees));
            } else {
                self.tpd.set_quote_annotations(s, trees);
            }
        }
    }
}

/// Orders the holes of quote `root` as dotty fills them (`PickledQuotes.spliceTerms`): by a
/// pre-order walk of its tree that takes a definition's annotations in `annotations` before its
/// children.
pub fn holes_in_order(
    tpd: &Tpd,
    root: TNodeId,
    annotations: &[(SymbolId, Vec<TNodeId>)],
    holes: Vec<QuoteHole>,
) -> Vec<QuoteHole> {
    let mut walked = Vec::new();
    walk(tpd, root, annotations, &mut walked);
    let mut holes: Vec<Option<QuoteHole>> = holes.into_iter().map(Some).collect();
    let mut ordered = Vec::with_capacity(holes.len());
    for t in walked {
        if let Some(h) = holes.iter_mut().find(|h| h.as_ref().is_some_and(|h| h.node == t)) {
            ordered.extend(h.take());
        }
    }
    ordered.extend(holes.into_iter().flatten());
    ordered
}

/// Lists the trees under `t` in the order of `holes_in_order`.
fn walk(tpd: &Tpd, t: TNodeId, annotations: &[(SymbolId, Vec<TNodeId>)], out: &mut Vec<TNodeId>) {
    out.push(t);
    let defines = matches!(tpd.tree(t), T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. });
    if let Some(s) = tpd.sym(t).filter(|_| defines)
        && let Some((_, trees)) = annotations.iter().find(|(a, _)| *a == s)
    {
        trees.iter().for_each(|&a| walk(tpd, a, annotations, out));
    }
    for c in tpd.children(t).to_vec() {
        walk(tpd, c, annotations, out);
    }
}
