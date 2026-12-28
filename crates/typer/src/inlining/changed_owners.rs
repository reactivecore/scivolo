// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/quoted/PickledQuotes.scala
//! `Tree.changeOwner` of `quotes.reflect`, and quotes with their holes filled.

use super::reflect_beta::NoHost;
use super::{Inlining, Reflect, Unsupported};
use crate::tpd::{TNodeId, Tree as T, TreeTypeMap};
use crate::typer::Refusal;
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use syntax::names::FreshNames;
use tasty::SymbolId;

/// The tree filling a quote's hole, and whether it takes the hole's span, as a tree from the
/// file of the macro call does.
#[derive(Clone, Copy)]
pub struct Filling {
    pub tree: TNodeId,
    pub at_hole: bool,
}

/// The fillings of quotes' holes by placeholder, none for an open hole.
pub type Fillings = FxHashMap<TNodeId, Option<Filling>>;

/// The trees and symbols copied while a macro ran, each with its copy.
#[derive(Clone, Default)]
pub struct Copies {
    pub trees: Vec<(TNodeId, TNodeId)>,
    pub symbols: Vec<(SymbolId, SymbolId)>,
    /// The holes filled, each with its filling's copy.
    pub fillings: Vec<FilledHole>,
}

/// A quote's hole filled: the quote, the hole's span, the tree filling it, its copy and the owner.
#[derive(Clone, Copy)]
pub struct FilledHole {
    pub quote: TNodeId,
    pub hole: Span,
    pub filling: TNodeId,
    pub copy: TNodeId,
    /// The innermost definition in the quote around the hole.
    pub owner: Option<SymbolId>,
}

impl Reflect<'_> {
    /// Copies `t` with fresh symbols for its definitions, the outermost ones owned by `new`
    /// (dotty's `changeNonLocalOwners`, a `TreeTypeMap`); `t` itself if it is a definition, which
    /// keeps its symbol and owner, or if it defines nothing. Gives the copy and what was copied
    /// for it.
    pub fn change_owner(&mut self, t: TNodeId, new: SymbolId) -> Result<(TNodeId, Copies), Refusal> {
        if super::macro_definitions::is_definition(self.tpd.tree(t)) || !self.defines(t) {
            return Ok((t, Copies::default()));
        }
        self.copying(|i| {
            let copy = i.fresh_copy(t)?;
            i.reown(copy, new);
            Ok(copy)
        })
    }

    /// Copies quote `t`, whose definitions keep their symbols, with its holes replaced by copies
    /// of their `fillings` with fresh symbols (dotty's `PickledQuotes.spliceTerms`). Refuses an
    /// open hole. Gives the copy and what was copied for it.
    pub fn fill_holes(&mut self, t: TNodeId, fillings: &Fillings) -> Result<(TNodeId, Copies), Refusal> {
        let mut filled = Vec::new();
        let (copy, mut copies) = self.copying(|i| {
            let kept = i.symbols_defined_in(t).into_iter().map(|s| (s, s)).collect();
            i.copy_filled(fillings, &TreeTypeMap { syms: kept, ..TreeTypeMap::default() }, t, &mut filled)
        })?;
        copies.fillings = filled;
        Ok((copy, copies))
    }

    /// Runs `copy`; gives the tree it makes and what it copied.
    pub fn copying(
        &mut self,
        copy: impl FnOnce(&mut Inlining<'_>) -> Result<TNodeId, Unsupported>,
    ) -> Result<(TNodeId, Copies), Refusal> {
        let mut fresh = FreshNames::default();
        let mut host = NoHost::default();
        let mut i =
            Inlining::new((&mut *self.u, &mut *self.tpd), (&mut *self.names, &mut fresh), &mut host, false);
        let made = copy(&mut i).map_err(|e| e.refusal)?;
        Ok((made, host.copied))
    }

    /// Whether `t` defines a symbol: a value, method, type, class or pattern variable.
    pub fn defines(&self, t: TNodeId) -> bool {
        let mut todo = vec![t];
        while let Some(n) = todo.pop() {
            let tree = self.tpd.tree(n);
            if super::macro_definitions::is_definition(tree) || matches!(tree, T::Bind { .. }) {
                return true;
            }
            todo.extend(self.tpd.children(n));
        }
        false
    }
}

impl Inlining<'_> {
    /// Copies `t`, inside a copy through `outer`, with its holes replaced by copies of their
    /// fillings, whose outermost definitions the definition enclosing the hole in `t` owns. Lists
    /// each filling with its copy in `filled`.
    fn copy_filled(
        &mut self,
        fillings: &Fillings,
        outer: &TreeTypeMap,
        t: TNodeId,
        filled: &mut Vec<FilledHole>,
    ) -> Result<TNodeId, Unsupported> {
        let mut owners = FxHashMap::default();
        self.hole_owners(t, None, fillings, &mut owners);
        let mut m =
            TreeTypeMap { syms: outer.syms.clone(), classes: outer.classes, ..TreeTypeMap::default() };
        let mut failed = None;

        let copy = self.copy(&mut m, t, &mut |i, m, hole| {
            let &filling = fillings.get(&hole)?;
            let Some(Filling { tree, at_hole }) = filling else {
                let open = (i.tpd.span(hole), "quotes.reflect on a quote with an open hole");
                failed.get_or_insert(open.into());
                return Some(hole);
            };
            let copy = match i.copy_filled(fillings, m, tree, filled) {
                Ok(copy) => copy,
                Err(e) => {
                    failed.get_or_insert(e);
                    return Some(hole);
                }
            };
            let owner = owners.get(&hole).copied();
            filled.push(FilledHole { quote: t, hole: i.tpd.span(hole), filling: tree, copy, owner });
            if let Some(&owner) = owners.get(&hole) {
                i.reown(copy, m.syms.get(&owner).copied().unwrap_or(owner));
            }
            if at_hole {
                i.position_at(copy, i.tpd.span(hole));
            }
            Some(copy)
        })?;
        failed.map_or(Ok(copy), Err)
    }
}

/// Whether `t` is the tree of an inline call that `Inlined` tree `parent` keeps, whose
/// definitions are not `parent`'s.
pub fn is_kept_call(parent: &T, t: TNodeId) -> bool {
    matches!(*parent, T::Inlined { call: Some(call), .. } if call == t)
}
