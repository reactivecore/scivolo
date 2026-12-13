// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! `Tree.changeOwner`.

use super::Fallible;
use super::decode::Expr;
use crate::host::Host;
use tasty::SymbolId;
use typer::inlining::{Answer, Copies};
use typer::tpd::TNodeId;

impl Host {
    /// `Tree.changeOwner(owner)` of `e`: the number of a copy of it with its holes filled, its
    /// outermost definitions owned by `owner`, `e` left as it is (dotty's `changeNonLocalOwners`).
    pub fn change_owner(&mut self, e: Expr, owner: SymbolId) -> Fallible<i32> {
        let found = self.found_arguments();
        let fillings = self.fillings(&found);
        let (copy, copies) = self.reflect().change_owner(e.tree, owner, fillings)?;
        self.note_copies(copies);
        Ok(self.add_copy(e.number as u32, copy) as i32)
    }

    /// Gives the symbols of `copies` the annotations of their originals, and keeps `copies` for
    /// the typer.
    fn note_copies(&mut self, copies: Copies) {
        for annotations in [&mut self.typer.annotations, &mut self.made.annotations] {
            for (s, copy) in &copies.symbols {
                if let Some(annots) = annotations.get(s).cloned() {
                    annotations.insert(*copy, annots);
                }
            }
        }
        self.made.copied.trees.extend(copies.trees);
        self.made.copied.symbols.extend(copies.symbols);
    }

    /// Lists the implicit arguments the typer found for the macro and their copies.
    pub fn found_arguments(&self) -> Vec<TNodeId> {
        let found = self.typer.searched.iter();
        let mut found: Vec<TNodeId> =
            found.filter_map(|(_, a)| if let &Answer::Found(f) = a { Some(f) } else { None }).collect();
        if !found.is_empty() {
            for &(original, copy) in &self.made.copied.trees {
                if found.contains(&original) {
                    found.push(copy);
                }
            }
        }
        found
    }
}
