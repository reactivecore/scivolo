//! The holes of the macro's quotes: those implicit searches run in, and their fillings.

use super::{Expr, Host, Unpickled};
use crate::reflect::Fallible;
use typer::Refusal;
use typer::inlining::{Filling, Fillings};
use typer::tpd::TNodeId;

impl Host {
    /// The fillings of the holes of all quotes and the types of their spliced type symbols; a
    /// tree that is no quote takes its hole's span, but for an implicit argument of `found`.
    pub fn fillings(&self, found: &[TNodeId]) -> Fillings {
        let filling = |e: u32| {
            let tree = self.tree(e).ok()?;
            let quoted = matches!(self.exprs.get(e as usize), Some(Expr::Quote(_)));
            Some(Filling { tree, at_hole: !quoted && !found.contains(&tree) })
        };
        let quotes = self.exprs.iter().filter_map(|e| if let Expr::Quote(q) = e { Some(q) } else { None });
        let holes = quotes.flat_map(|q| &q.holes).map(|h| (h.placeholder, h.filled.and_then(filling)));
        Fillings { holes: holes.collect(), spliced: self.spliced_types().into_iter().collect() }
    }

    /// Adds copy `tree` of expression `original`, whose holes it has no more: a quote if
    /// `original` is one.
    pub fn add_copy(&mut self, original: u32, tree: TNodeId) -> u32 {
        match self.exprs.get(original as usize) {
            Some(Expr::Quote(_)) => {
                let quote = Unpickled { root: tree, spliced: Vec::new(), holes: Vec::new() };
                self.exprs.push(Expr::Quote(quote));
                self.exprs.len() as u32 - 1
            }
            _ => self.add_tree(tree),
        }
    }

    /// The roots of the quotes with an open hole, and the first open one, which the macro runs in.
    pub fn running_holes(&self) -> Vec<(TNodeId, TNodeId)> {
        let open = |e: &Expr| match e {
            Expr::Quote(q) => q.holes.iter().find(|h| h.filled.is_none()).map(|h| (q.root, h.placeholder)),
            _ => None,
        };
        self.exprs.iter().filter_map(open).collect()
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
