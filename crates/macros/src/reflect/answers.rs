//! The answers of the typer to the implicit searches, questions of sealed children, definitions to
//! complete and overloaded calls of earlier runs of an expansion, reused in the next run.

use super::implicits::SEARCH;
use super::{Fallible, Refusal};
use crate::host::Host;
use tasty::{SymbolId, TypeId};
use typer::inlining::{Answer, OverloadedCall, Question, Search};
use typer::tpd::{TNodeId, Tree as T};

/// The refusal that stops a run asking the typer for the children of a sealed class.
const CHILDREN: Refusal = Refusal::search("the children of a sealed class the typer answers");
/// The refusal that stops a run asking the typer to complete a definition.
const COMPLETE: Refusal = Refusal::search("a definition the typer completes");
/// The refusal that stops a run asking the typer for the method of an overloaded call.
const OVERLOADED: Refusal = Refusal::search("the method of an overloaded call the typer chooses");
/// The refusal that stops a run asking the typer for the type of a function value.
const SAM: Refusal = Refusal::search("the type of a function value the typer determines");
/// The refusal of an overloaded call for which dotty's assertion fails.
const NO_CHOICE: Refusal = Refusal::gap("Select.overloaded without one most specific applicable alternative");

impl Host {
    /// Answers `search` as an earlier run's answer of the same search: `[1, tree]` for the one
    /// found, `[0, k]` for none, `[2, k]` for several, `k` the number of the answer
    /// (`search_explanation`); `SEARCH` asking the typer if no run asked it.
    pub fn answered(&mut self, search: Search) -> Fallible<Vec<i32>> {
        let at = self.typer.searched.iter().position(|(s, _)| self.same_search(s, &search));
        let answered = match at.map(|k| self.typer.searched[k].clone()) {
            Some((Question::Implicit(earlier), Answer::Found(t))) => {
                let t = self.relocated(t, &earlier.locals.concat(), &search.locals.concat())?;
                self.typer.searched[at.expect("found")].1 = Answer::Found(t);
                Some(Answer::Found(t))
            }
            answered => answered.map(|(_, a)| a),
        };
        match answered {
            Some(Answer::Found(t)) => {
                self.note_found(t);
                Ok(vec![1, self.add_tree(t) as i32])
            }
            Some(Answer::Missing(_)) => Ok(vec![0, at.expect("found") as i32]),
            Some(Answer::Ambiguous(_)) => Ok(vec![2, at.expect("found") as i32]),
            Some(Answer::Children(_) | Answer::Completed | Answer::Chosen(_) | Answer::Sam(_)) | None => {
                self.typer.wanted.get_or_insert(Question::Implicit(search));
                Err(SEARCH)
            }
        }
    }

    /// Gets the explanation of the failed search that the typer's answer number `k` is about.
    pub fn search_explanation(&self, k: i32) -> Fallible<String> {
        match self.typer.searched.get(k as usize) {
            Some((_, Answer::Missing(why) | Answer::Ambiguous(why))) => Ok(why.clone()),
            _ => Err(Refusal::internal("the explanation of a search that did not fail")),
        }
    }

    /// Lists the children of sealed class `s` as the typer answered them in this or an earlier
    /// run; `CHILDREN` asking the typer if no run asked it.
    pub fn answered_children(&mut self, s: SymbolId) -> Fallible<Vec<SymbolId>> {
        let asked = Question::Children(s);
        match self.typer.searched.iter().find(|(q, _)| *q == asked) {
            Some((_, Answer::Children(children))) => Ok(children.clone()),
            _ => {
                self.typer.wanted.get_or_insert(asked);
                Err(CHILDREN)
            }
        }
    }

    /// Asks the typer to complete `s`; refused with `COMPLETE` until it has.
    pub fn answered_completion(&mut self, s: SymbolId) -> Fallible<()> {
        let asked = Question::Complete(s);
        match self.typer.searched.iter().any(|(q, _)| *q == asked) {
            true => Ok(()),
            false => {
                self.typer.wanted.get_or_insert(asked);
                Err(COMPLETE)
            }
        }
    }

    /// Gives the method the typer chose for `call` in this or an earlier run; `OVERLOADED` asking
    /// the typer if no run asked it. Refused where none or several apply.
    pub fn answered_choice(&mut self, call: OverloadedCall) -> Fallible<SymbolId> {
        let asked = Question::Overloaded(call);
        match self.typer.searched.iter().find(|(q, _)| *q == asked) {
            Some((_, Answer::Chosen(chosen))) => chosen.ok_or(NO_CHOICE),
            _ => {
                self.typer.wanted.get_or_insert(asked);
                Err(OVERLOADED)
            }
        }
    }

    /// Gives the type a function value of type `function` gets for a parameter of type `formal`, as
    /// the typer answered in this or an earlier run; `SAM` asking the typer if no run asked it.
    pub fn answered_sam(&mut self, function: TypeId, formal: TypeId) -> Fallible<Option<TypeId>> {
        let asked = Question::Sam { function, formal };
        match self.typer.searched.iter().find(|(q, _)| *q == asked) {
            Some(&(_, Answer::Sam(tpe))) => Ok(tpe),
            _ => {
                self.typer.wanted.get_or_insert(asked);
                Err(SAM)
            }
        }
    }

    /// Whether `earlier`, a question of an earlier run, is `search`, whose local candidates are
    /// those of this run in the same scopes and order and whose owner is that of this run.
    fn same_search(&self, earlier: &Question, search: &Search) -> bool {
        let Question::Implicit(earlier) = earlier else { return false };
        let names = |s: &Search| {
            let level =
                |l: &Vec<SymbolId>| l.iter().map(|&d| self.u.symbol(d).name.clone()).collect::<Vec<_>>();
            s.locals.iter().map(level).collect::<Vec<_>>()
        };
        let path = |s: &Search| s.owner.map(|o| self.owner_path(o));
        earlier.pt == search.pt
            && earlier.ignored == search.ignored
            && names(earlier) == names(search)
            && earlier.same_named == search.same_named
            && path(earlier) == path(search)
    }

    /// Lists the names of definition `s` and its owners, innermost first.
    pub fn owner_path(&self, s: SymbolId) -> Vec<String> {
        let owners = std::iter::successors(Some(s), |&o| self.u.symbol(o).owner);
        owners.map(|o| self.u.symbol(o).name.clone()).collect()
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
