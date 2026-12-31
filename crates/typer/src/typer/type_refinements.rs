// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The type members of refined type trees, each typed when first needed (dotty's
//! `typedRefinedTypeTree` and the `TypeDefCompleter` of a member).

use super::refinement_members::Refinement;
use super::{Refusal, Typer};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, Tree};
use tasty::{SymbolId, Type};

impl Typer<'_> {
    /// Type refinement `r`, its symbol entered by `refinement_scope`: its info, typed now unless
    /// another member needed it first, and its typed definition; `Err` with the tree of a refusal.
    pub fn type_refinement(&mut self, r: NodeId, ctx: Ctx) -> Result<Refinement, TNodeId> {
        let Tree::TypeDef { name, .. } = *self.ast.tree(r) else { unreachable!("a type refinement") };
        let text = self.text(name.name).to_owned();
        let sym = self.syms.by_tree[&r];
        if self.syms.pending_types.remove(&sym).is_some() {
            self.refinement_info(sym, r, ctx).map_err(|what| self.unsupported(r, what))?;
        }
        self.syms.enter_tree(r, sym);
        let tree = self.typed_type_def(r, Ctx { owner: sym, ..ctx });
        Ok((text, self.u.info(sym), tree))
    }

    /// Types the info of refinement member `sym` of definition `r` in `ctx` when an earlier
    /// member refers to it; a refusal is reported at `r` and leaves `sym` an error info.
    pub fn complete_refinement(&mut self, sym: SymbolId, r: NodeId, ctx: Ctx) {
        if let Err(what) = self.refinement_info(sym, r, ctx) {
            self.unsupported(r, what);
            let error = self.u.intern_type(Type::Error);
            self.u.set_info(sym, error);
        }
    }

    /// Finds the first of type refinements `items`, all typed, whose lower bound does not conform
    /// to its upper bound, as `type F >: String <: Int`, but for `Null` below a type parameter, as
    /// `type F >: Null <: T`, which holds for some arguments and lets nothing but `null` pass.
    pub fn conflicting_refinement(&mut self, items: &[NodeId]) -> Option<NodeId> {
        items.iter().copied().find(|r| {
            let Some(&sym) = self.syms.by_tree.get(r) else { return false };
            let info = self.u.info(sym);
            let Some((lo, hi)) = self.u.bounds(info) else { return false };
            let is_null = self.u.class_symbol(lo) == Some(self.u.defn().null);
            !(self.u.is_subtype(lo, hi) || is_null && self.is_abstract_type(hi))
        })
    }

    /// Sets the info of refinement member `sym` from its right-hand side in `r` and checks it
    /// for cycles; `Err` for an unsupported type or an alias referring to itself.
    fn refinement_info(&mut self, sym: SymbolId, r: NodeId, ctx: Ctx) -> Result<(), Refusal> {
        let Tree::TypeDef { rhs, .. } = *self.ast.tree(r) else { unreachable!("a type refinement") };
        let info = self.type_def_info(rhs, Ctx { owner: sym, ..ctx });
        let info = match *self.u.ty(info) {
            Type::Error => return Err(Refusal::gap("refinement of an unsupported type")),
            Type::Lambda { .. } => self.u.intern_type(Type::Alias(info)),
            _ => info,
        };
        if self.aliases_itself(sym, info) {
            return Err(Refusal::gap("refinement alias referring to itself"));
        }
        self.u.set_info(sym, info);
        self.check_non_cyclic(sym, info, r);
        Ok(())
    }
}
