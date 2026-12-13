// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/quoted/PickledQuotes.scala
//! `Tree.changeOwner` of `quotes.reflect`.

use super::reflect_beta::NoHost;
use super::spliced_types::resolved;
use super::{Inlining, Reflect, Unsupported};
use crate::tpd::{TNodeId, Tree as T, TreeTypeMap};
use crate::typer::Refusal;
use rustc_hash::FxHashMap;
use syntax::names::FreshNames;
use tasty::{Kind, SymbolId, TypeId};

/// The tree filling a quote's hole, and whether it takes the hole's span, as a tree from the
/// file of the macro call does.
#[derive(Clone, Copy)]
pub struct Filling {
    pub tree: TNodeId,
    pub at_hole: bool,
}

/// What a macro filled its quotes with: the filling of each hole by placeholder, none for an open
/// one, and the type of each spliced type symbol.
pub struct Fillings {
    pub holes: FxHashMap<TNodeId, Option<Filling>>,
    pub spliced: FxHashMap<SymbolId, TypeId>,
}

/// The trees and symbols copied while a macro ran, each with its copy.
#[derive(Clone, Default)]
pub struct Copies {
    pub trees: Vec<(TNodeId, TNodeId)>,
    pub symbols: Vec<(SymbolId, SymbolId)>,
}

impl Reflect<'_> {
    /// Copies `t` with fresh symbols for its definitions, the outermost ones owned by `new`
    /// (dotty's `changeNonLocalOwners`, a `TreeTypeMap`), the holes of its quotes replaced by
    /// copies of their fillings; `t` itself if it is a definition owned by a package. Refuses a
    /// quote with an open hole. Gives the copy and what was copied for it.
    pub fn change_owner(
        &mut self,
        t: TNodeId,
        new: SymbolId,
        mut fillings: Fillings,
    ) -> Result<(TNodeId, Copies), Refusal> {
        let defined = self.tpd.sym(t).filter(|_| super::macro_definitions::is_definition(self.tpd.tree(t)));
        let owner = defined.and_then(|s| self.u.symbol(s).owner);
        if owner.is_some_and(|o| self.u.symbol(o).kind == Kind::Package) {
            return Ok((t, Copies::default()));
        }
        let mut fresh = FreshNames::default();
        let mut host = NoHost::default();
        fillings.spliced = resolved(self.u, &fillings.spliced);
        let mut i =
            Inlining::new((&mut *self.u, &mut *self.tpd), (&mut *self.names, &mut fresh), &mut host, false);
        let copy = i.copy_filled(&fillings, &TreeTypeMap::default(), t).map_err(|e| e.refusal)?;
        i.reown(copy, new);
        Ok((copy, host.copied))
    }
}

impl Inlining<'_> {
    /// Copies `t`, inside a copy through `outer`, with its holes replaced by copies of their
    /// fillings, whose outermost definitions the definition enclosing the hole in `t` owns.
    fn copy_filled(
        &mut self,
        fillings: &Fillings,
        outer: &TreeTypeMap,
        t: TNodeId,
    ) -> Result<TNodeId, Unsupported> {
        let mut owners = FxHashMap::default();
        self.hole_owners(t, None, &fillings.holes, &mut owners);
        let mut m = TreeTypeMap {
            refs: fillings.spliced.clone(),
            syms: outer.syms.clone(),
            classes: outer.classes,
            ..TreeTypeMap::default()
        };
        let mut failed = None;

        let copy = self.copy(&mut m, t, &mut |i, m, hole| {
            let &filling = fillings.holes.get(&hole)?;
            let Some(Filling { tree, at_hole }) = filling else {
                let open = (i.tpd.span(hole), "Tree.changeOwner of a quote with an open hole");
                failed.get_or_insert(open.into());
                return Some(hole);
            };
            let copy = i.copy_filled(fillings, m, tree).unwrap_or_else(|e| {
                failed.get_or_insert(e);
                hole
            });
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
