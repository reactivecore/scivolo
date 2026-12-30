// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeTypeMap.scala
//   compiler/src/dotty/tools/dotc/quoted/PickledQuotes.scala
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! The definitions whose trees dotty's symbols keep (`Symbol.defTree`), which `Term.underlying`
//! looks through.

use crate::host::Host;
use std::collections::{HashMap, HashSet};
use tasty::SymbolId;
use typer::inlining::Copies;
use typer::tpd::{Mark, TNodeId, Tree as T};

/// The definitions of the macro's quotes that keep their trees.
#[derive(Default)]
pub struct QuoteDefinitions {
    /// The definition of each symbol.
    trees: HashMap<SymbolId, TNodeId>,
    /// The quotes unpickled, by their pickle: dotty copies the definitions of one unpickled again.
    unpickled: HashSet<String>,
    /// The innermost definition around the hole each quote was unpickled in, by the quote's root.
    owners: HashMap<TNodeId, SymbolId>,
}

impl Host {
    /// `Term.underlying`.
    pub fn underlying(&mut self, t: TNodeId) -> TNodeId {
        self.underlying_of(t, false)
    }

    /// `Term.underlyingArgument`.
    pub fn underlying_argument(&mut self, t: TNodeId) -> TNodeId {
        self.underlying_of(t, true)
    }

    /// The underlying tree of `t`, only of proxies if `proxies`. A symbol keeps its definition if
    /// a quote of the macro defines it (`QuoteDefinitions`), or if it was defined before the macro
    /// ran, but for one in an argument, which dotty's `Splicer` copies.
    fn underlying_of(&mut self, t: TNodeId, proxies: bool) -> TNodeId {
        self.in_args(self.owner);
        let first_made = self.first_made;
        let (quotes, args) = (&self.made.quote_definitions.trees, &self.made.args);
        let mut r = typer::inlining::Reflect {
            u: &mut self.u,
            tpd: &mut self.tpd,
            names: &mut self.names,
            span: self.expansion,
        };
        let mut definition = |r: &mut typer::inlining::Reflect<'_>, s: SymbolId| {
            if let Some(&d) = quotes.get(&s) {
                return Some(d);
            }
            if s.0 >= first_made.0 || args.defines(s) || !r.tpd.keeps_definition(s) {
                return None;
            }
            let definitions = r.tpd.definitions(s);
            definitions.into_iter().rev().find(|&d| !r.tpd.has_mark(d, Mark::MadeFromSymbol))
        };
        match proxies {
            true => r.underlying_argument(t, &mut definition),
            false => r.underlying(t, &mut definition),
        }
    }

    /// Notes the definitions of quote `root`, unpickled from `pickled`, with the symbols `copies`
    /// lists copied to fill its type holes. They keep their trees if this macro unpickles it for
    /// the first time (dotty's `QuotesCache`), but for a block whose definitions the types filled
    /// in change (`TreeTypeMap.withMappedSyms`).
    pub fn note_quote_definitions(&mut self, pickled: &str, root: TNodeId, copies: &Copies) {
        if let Some(owner) = self.running_owner() {
            self.made.quote_definitions.owners.insert(root, owner);
        }
        if !self.made.quote_definitions.unpickled.insert(pickled.to_owned()) {
            return;
        }

        let originals: HashMap<SymbolId, SymbolId> = copies.symbols.iter().map(|&(s, c)| (c, s)).collect();
        let mut todo = vec![(root, false)];
        while let Some((t, changed)) = todo.pop() {
            let stats = match *self.tpd.tree(t) {
                T::Block { stats, .. } => self.tpd.items(stats).to_vec(),
                T::ValDef { .. } | T::DefDef { .. } => vec![t],
                _ => Vec::new(),
            };
            let symbols: Vec<SymbolId> = stats.iter().filter_map(|&s| self.tpd.sym(s)).collect();
            let changed = changed
                || symbols
                    .iter()
                    .any(|&s| originals.get(&s).is_some_and(|&o| self.u.info(o) != self.u.info(s)));
            if let (T::ValDef { .. } | T::DefDef { .. }, Some(s), false) =
                (self.tpd.tree(t), self.tpd.sym(t), changed)
            {
                self.made.quote_definitions.trees.insert(s, t);
            }
            for c in self.tpd.children(t) {
                todo.push((c, changed && stats.contains(&c)));
            }
        }
    }

    /// Notes the definitions of `filled`, a quote with its holes filled as `copies` lists: its own
    /// ones keep their trees, those of a filling if dotty does not copy them, as their owner is
    /// already the one of the hole (`QuoteUtils.changeOwnerOfTree`).
    pub fn note_filled_definitions(&mut self, filled: TNodeId, copies: &Copies) {
        let mut kept: HashMap<SymbolId, bool> = (copies.symbols.iter())
            .map(|&(s, copy)| (copy, self.made.quote_definitions.trees.contains_key(&s)))
            .collect();
        for f in &copies.fillings {
            if self.made.quote_definitions.owners.get(&f.filling).copied() != f.owner {
                for s in self.tpd.symbols_defined_in(f.copy) {
                    kept.insert(s, false);
                }
            }
        }

        let mut todo = vec![filled];
        while let Some(t) = todo.pop() {
            let keeps = |s: SymbolId| {
                let own = self.made.quote_definitions.trees.contains_key(&s);
                kept.get(&s).copied().unwrap_or(own)
            };
            if let (T::ValDef { .. } | T::DefDef { .. }, Some(s)) = (self.tpd.tree(t), self.tpd.sym(t))
                && keeps(s)
            {
                self.made.quote_definitions.trees.insert(s, t);
            }
            todo.extend(self.tpd.children(t));
        }
    }

    /// The innermost definition around the hole the macro fills, in the quote of the hole or in
    /// those around it.
    fn running_owner(&mut self) -> Option<SymbolId> {
        let (quote, hole) = self.innermost_hole()?;
        let around = self.definition_around(quote, hole).flatten();
        around.or_else(|| self.made.quote_definitions.owners.get(&quote).copied())
    }
}
