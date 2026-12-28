// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! The implicit searches in progress and the dictionary of by-name implicits (dotty's
//! `SearchHistory`, `OpenSearch`, `SearchRoot`, `recursiveRef`).

use super::super::Typer;
use super::super::refusal::Refusal;
use super::candidates::Candidate;
use super::dictionary::{Dictionary, next_number};
use super::failed_inlines::{FailedInlines, unless_failed};
use super::measures::Measure;
use super::memos::cannot_fit_memoized;
use super::misfits::{DIVERGING, NOT_IMPLICIT, OTHER_TYPE};
use super::search::ImplicitSearch;
use super::search_limit::Tries;
use super::views::ViewProto;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::TypeId;

/// A candidate being tried for a type, by name or not; `view` for a conversion's, `proto` if that
/// is searched for a member rather than for a type.
pub struct Open {
    pub cand: Candidate,
    pub pt: TypeId,
    pub by_name: bool,
    pub view: bool,
    pub proto: Option<ViewProto>,
    /// `typeSize` and `coveringSet` of `pt`: as it was when opened if it has type variables, which
    /// the nested searches of a candidate with parameters bound further, else once asked for.
    pub measure: Option<Measure>,
}

/// A by-name implicit under construction: its type, number, the trees that refer to it, and its
/// definition once found.
#[derive(Clone)]
pub struct Lazy {
    pub tpe: TypeId,
    pub number: u32,
    pub refs: Vec<TNodeId>,
    pub rhs: Option<TNodeId>,
}

#[derive(Default)]
pub struct History {
    pub open: Vec<Open>,
    /// How many of `open` are around the code of a `typeChecks` being typed.
    pub around_checked: usize,
    pub lazies: Vec<Lazy>,
    /// The last `$_lazy_implicit_$N` each file that has one used.
    pub names: FxHashMap<usize, u32>,
    tries: Tries,
    /// The two candidates the last outermost search found ambiguous, if it failed so.
    pub ambiguity: Option<(Candidate, Candidate)>,
    /// Dotty's error for the last mirror whose expected type asked for other element types or
    /// labels (`OTHER_ELEMENTS`).
    pub mirror_mismatch: Option<String>,
    pub failed_inlines: FailedInlines,
}

/// The dictionary and its name counters, to restore after an attempt.
pub type Snapshot = (Vec<Lazy>, FxHashMap<usize, u32>);

/// The refusal of a search whose dictionary depends on attempts dotty may not make.
pub const STALE: Refusal = Refusal::gap("by-name implicit of a discarded candidate");

impl History {
    /// Counts a candidate about to be tried (dotty's `searchTooLarge`).
    pub fn count_try(&mut self) -> Result<(), Refusal> {
        self.tries.count(self.open.is_empty())
    }

    pub fn snapshot(&self) -> Snapshot {
        (self.lazies.clone(), self.names.clone())
    }

    pub fn restore(&mut self, (lazies, names): Snapshot) {
        self.lazies = lazies;
        self.names = names;
    }

    /// Whether the dictionary has implicits or definitions that `before` lacks.
    pub fn changed(&self, (before, _): &Snapshot) -> bool {
        self.lazies.len() != before.len()
            || self.lazies.iter().zip(before).any(|(a, b)| (a.tpe, a.rhs) != (b.tpe, b.rhs))
    }
}

/// The implicit argument of an outermost search `found`, with its dictionary of by-name
/// implicits (dotty's `emitDictionary`).
pub fn emitted(
    t: &mut Typer<'_>,
    found: Result<TNodeId, Refusal>,
    at: Span,
    ctx: Ctx,
) -> Result<TNodeId, Refusal> {
    match found {
        Ok(tree) => Dictionary::take(t, at, ctx.owner).around(t, tree),
        Err(what) if t.history.lazies.is_empty() => Err(what),
        Err(_) => {
            t.history.lazies.clear();
            Err(STALE)
        }
    }
}

impl ImplicitSearch {
    /// Candidate `c` tried within the history, unless it diverges; a successful result defines
    /// the by-name implicit of `pt` if there is one (dotty's `tryImplicit`). If `shallow`, only
    /// whether its type fits, without its implicit arguments.
    pub fn tried(&self, t: &mut Typer<'_>, c: Candidate, shallow: bool) -> Result<TNodeId, Refusal> {
        let (pt, by_name) = (self.pt, self.by_name);
        t.complete(c.sym);
        if !t.u.symbol(c.sym).is_implicit() {
            return Err(NOT_IMPLICIT);
        }
        let info = t.u.info(c.sym);
        let result = t.types().final_result(info);
        if let Some(k) = t.u.class_symbol(result) {
            t.complete(k);
        }
        t.complete_refined_members(result, pt);
        if cannot_fit_memoized(t, c.sym, pt)
            || t.types().is_function_type(pt) && !self.is_eligible(t, c)
            || self.is_unseen_fit(t, c)
        {
            return Err(OTHER_TYPE);
        }
        if self.diverges(t, c)? {
            return Err(DIVERGING);
        }
        if !shallow {
            t.history.count_try()?;
        }
        let nests = !t.u.param_clauses(info).is_empty();
        let open_pt = nests && !t.types().is_fully_defined(pt);
        let measure = if open_pt { Measure::of(&mut t.types(), pt).ok() } else { None };
        t.history.open.push(Open { cand: c, pt, by_name, view: false, proto: None, measure });
        let tried = self.try_implicit(t, c, shallow);
        t.history.open.pop();
        let tree = tried.and_then(|tree| unless_failed(t, tree))?;
        if shallow {
            return Ok(tree);
        }
        let Some(i) = lazy_of(t, pt) else { return Ok(tree) };
        t.history.lazies[i].rhs = Some(tree);
        let span = t.tpd.span(tree);
        Ok(lazy_ref(t, i, span))
    }

    /// A reference to the by-name implicit of `pt` constructed or under construction, the knot
    /// tied if an open search for a subtype lies beyond a by-name argument (dotty's
    /// `recursiveRef`).
    pub fn recursive_ref(&self, t: &mut Typer<'_>) -> Result<Option<TNodeId>, Refusal> {
        let (pt, at) = (self.pt, self.at);
        if let Some(i) = lazy_of(t, pt) {
            return Ok(Some(lazy_ref(t, i, at.start_pos())));
        }
        let around = t.history.around_checked;
        if !self.by_name && !t.history.open[around..].iter().any(|o| o.by_name) {
            return Ok(None);
        }
        let mut below = self.by_name;
        for i in (around..t.history.open.len()).rev() {
            let Open { pt: tp, by_name: tp_by_name, view, .. } = t.history.open[i];
            if !view && (below || tp_by_name) && t.types().conforms_or_undo(tp, pt) {
                return linked(t, tp, at).map(Some);
            }
            below |= tp_by_name;
        }
        Ok(None)
    }
}

/// A reference to the by-name implicit of `tpe`, entered if new (dotty's `linkBynameImplicit`).
fn linked(t: &mut Typer<'_>, tpe: TypeId, at: Span) -> Result<TNodeId, Refusal> {
    if t.history.open.iter().any(|o| o.view) {
        return Err(Refusal::gap("by-name implicit in a conversion"));
    }
    let i = match lazy_of(t, tpe) {
        Some(i) => i,
        None => {
            let number = next_number(t, at);
            t.history.lazies.push(Lazy { tpe, number, refs: Vec::new(), rhs: None });
            t.history.lazies.len() - 1
        }
    };
    Ok(lazy_ref(t, i, at.start_pos()))
}

/// The index of the by-name implicit of type `tpe`.
fn lazy_of(t: &mut Typer<'_>, tpe: TypeId) -> Option<usize> {
    let tpe = t.types().zonk(tpe);
    (0..t.history.lazies.len()).find(|&i| {
        let other = t.history.lazies[i].tpe;
        t.types().zonk(other) == tpe
    })
}

/// A placeholder reference to by-name implicit `i`, which the dictionary replaces.
fn lazy_ref(t: &mut Typer<'_>, i: usize, span: Span) -> TNodeId {
    let tpe = t.history.lazies[i].tpe;
    let name = t.names.intern(&format!("{}{}", names::name_kinds::LAZY_IMPLICIT, t.history.lazies[i].number));
    let name = syntax::ast::TName { name, is_type: false };
    let node = t.tpd.node(crate::tpd::Tree::Ident { name }, span, Some(tpe), None);
    t.history.lazies[i].refs.push(node);
    node
}
