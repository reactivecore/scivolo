//! The answers of the typer to the implicit searches of earlier runs of an expansion, reused in
//! the next run.

use super::implicits::SEARCH;
use super::{Fallible, Refusal};
use crate::host::Host;
use tasty::SymbolId;
use typer::inlining::{Answer, Search};
use typer::tpd::{TNodeId, Tree as T};

impl Host {
    /// Answers `search` as an earlier run's answer of the same search: `[1, tree]` for the one
    /// found, `[0]` for none, `[2]` for several; `SEARCH` asking the typer if no run asked it.
    pub fn answered(&mut self, search: Search) -> Fallible<Vec<i32>> {
        let at = self.typer.searched.iter().position(|(s, _)| self.same_search(s, &search));
        let answered = match at.map(|k| self.typer.searched[k].clone()) {
            Some((earlier, Answer::Found(t))) => {
                let t = self.relocated(t, &earlier.locals.concat(), &search.locals.concat())?;
                self.typer.searched[at.expect("found")].1 = Answer::Found(t);
                Some(Answer::Found(t))
            }
            answered => answered.map(|(_, a)| a),
        };
        match answered {
            Some(Answer::Found(t)) => Ok(vec![1, self.add_tree(t) as i32]),
            Some(Answer::Missing) => Ok(vec![0]),
            Some(Answer::Ambiguous) => Ok(vec![2]),
            None => {
                self.typer.wanted.get_or_insert(search);
                Err(SEARCH)
            }
        }
    }

    /// Whether `earlier`, a search of an earlier run, is `search`, whose local candidates are
    /// those of this run in the same scopes and order.
    fn same_search(&self, earlier: &Search, search: &Search) -> bool {
        let names = |s: &Search| {
            let level =
                |l: &Vec<SymbolId>| l.iter().map(|&d| self.u.symbol(d).name.clone()).collect::<Vec<_>>();
            s.locals.iter().map(level).collect::<Vec<_>>()
        };
        earlier.pt == search.pt && earlier.ignored == search.ignored && names(earlier) == names(search)
    }

    /// Argument `found` of an earlier run's search with local candidates `earlier`, referring
    /// to `now`'s instead, at its span.
    fn relocated(&mut self, found: TNodeId, earlier: &[SymbolId], now: &[SymbolId]) -> Fallible<TNodeId> {
        if let Some(i) = self.tpd.sym(found).and_then(|s| earlier.iter().position(|&l| l == s))
            && matches!(self.tpd.tree(found), T::Ident { .. } | T::Select { .. })
        {
            let span = self.tpd.span(found);
            let t = match *self.tpd.tree(found) {
                T::Ident { name } => {
                    let tpe = self.reflect().symbol_ref(now[i]);
                    self.tpd.node(T::Ident { name }, span, Some(tpe), Some(now[i]))
                }
                _ => self.reflect().ref_(now[i])?,
            };
            self.tpd.get_mut(t).span = span;
            return Ok(t);
        }
        let stale = self.tpd.fold(false, found, &mut |stale, t| {
            stale || self.tpd.sym(t).is_some_and(|s| earlier.contains(&s))
        });
        match stale {
            true => Err(Refusal::gap("an implicit argument applying a given of the quote")),
            false => Ok(found),
        }
    }
}
