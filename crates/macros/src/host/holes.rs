// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/quoted/PickledQuotes.scala
//! The holes of the macro's quotes: those implicit searches run in, and their fillings.

use super::{Expr, Host, Unpickled};
use crate::reflect::Fallible;
use typer::Refusal;
use typer::inlining::{Filling, Fillings};
use typer::tpd::TNodeId;

impl Host {
    /// Finds the tree of expression `expr` as `quotes.reflect` sees it: a quote's holes are
    /// replaced by copies of their fillings, made when the macro first looks at it (dotty's
    /// `PickledQuotes.spliceTerms`, which fills them when the quote is unpickled). Refuses a
    /// quote with an open hole.
    pub fn seen_tree(&mut self, expr: u32) -> Fallible<TNodeId> {
        if let Some(Expr::Quote(q)) = self.exprs.get(expr as usize)
            && !q.seen
            && !q.holes.is_empty()
        {
            let root = q.root;
            let fillings = self.fillings(expr);
            let annotated = q.annotated.clone();
            let (filled, mut copies) = self.reflect().fill_holes(root, &fillings)?;
            self.note_filled_definitions(filled, &copies);
            self.note_filled(root, filled, std::mem::take(&mut copies.fillings));
            self.note_copies(copies);
            for s in annotated {
                let trees = self.made.quote_annotations.get(&s).cloned().unwrap_or_default();
                let mut filled = Vec::with_capacity(trees.len());
                for t in trees {
                    let (f, mut copies) = self.reflect().fill_holes(t, &fillings)?;
                    self.note_filled(t, f, std::mem::take(&mut copies.fillings));
                    self.note_copies(copies);
                    filled.push(f);
                }
                self.made.quote_annotations.insert(s, filled);
            }
            if let Some(Expr::Quote(q)) = self.exprs.get_mut(expr as usize) {
                (q.root, q.seen) = (filled, true);
            }
        }
        self.tree(expr)
    }

    /// Lists the fillings of the holes of quote `expr` and of the quotes filling them; a tree
    /// that is no quote takes its hole's span, but for an implicit argument the typer found.
    fn fillings(&self, expr: u32) -> Fillings {
        let found = self.found_arguments();
        let (mut fillings, mut todo) = (Fillings::default(), vec![expr]);
        while let Some(e) = todo.pop() {
            let Some(Expr::Quote(q)) = self.exprs.get(e as usize) else { continue };
            for h in &q.holes {
                let filling = h.filled.and_then(|e| {
                    let tree = self.tree(e).ok()?;
                    let quoted = matches!(self.exprs.get(e as usize), Some(Expr::Quote(_)));
                    Some(Filling { tree, at_hole: !quoted && !found.contains(&tree) })
                });
                if fillings.insert(h.placeholder, filling).is_none() {
                    todo.extend(h.filled);
                }
            }
        }
        fillings
    }

    /// Adds copy `tree` of expression `original`: a quote if `original` is one.
    pub fn add_copy(&mut self, original: u32, tree: TNodeId) -> u32 {
        match self.exprs.get(original as usize) {
            Some(Expr::Quote(_)) => {
                let quote = Unpickled { root: tree, holes: Vec::new(), seen: true, annotated: Vec::new() };
                self.exprs.push(Expr::Quote(quote));
                self.exprs.len() as u32 - 1
            }
            _ => self.add_tree(tree),
        }
    }

    /// The roots of the quotes with an open hole, and the first open one, which the macro runs in.
    pub fn running_holes(&self) -> Vec<(TNodeId, TNodeId)> {
        self.exprs.iter().filter_map(open_hole).collect()
    }

    /// The root of the last quote with an open hole, and that hole.
    pub fn innermost_hole(&self) -> Option<(TNodeId, TNodeId)> {
        self.exprs.iter().rev().find_map(open_hole)
    }

    /// The root of quote `quote` and the placeholder of its hole `hole`.
    pub fn hole_at(&self, quote: i32, hole: i32) -> Fallible<(TNodeId, TNodeId)> {
        let found = match self.exprs.get(quote as u32 as usize) {
            Some(Expr::Quote(q)) => q.holes.get(hole as u32 as usize).map(|h| (q.root, h.placeholder)),
            _ => None,
        };
        found.ok_or(Refusal::internal("an implicit search in a hole the frontend did not make"))
    }
}

/// The root of `e` and its first open hole, if it is a quote with one.
fn open_hole(e: &Expr) -> Option<(TNodeId, TNodeId)> {
    let Expr::Quote(q) = e else { return None };
    q.holes.iter().find(|h| h.filled.is_none()).map(|h| (q.root, h.placeholder))
}
