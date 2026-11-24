// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Selections of a private constructor from where it is not accessible (dotty's
//! `CannotBeAccessed`, E173).

use super::Typer;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::NodeId;
use tasty::tags::PRIVATE;
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// `CannotBeAccessed` for selection `id` of `sym` through `prefix` in `ctx`, if `sym` is the
    /// only constructor of a class of the empty package, private but not `private[C]`, and
    /// inaccessible there, outside its subclasses: `new L(x)` of `class L private[this] (x: Long)`
    /// in object `L`. `None` for another member or where it is accessible.
    pub fn inaccessible_constructor(
        &mut self,
        id: NodeId,
        sym: SymbolId,
        prefix: TypeId,
        ctx: Ctx,
    ) -> Option<TNodeId> {
        let s = self.u.symbol(sym);
        let class = s.owner?;
        if s.name != nme::CONSTRUCTOR || !s.flags.has(PRIVATE) || self.syms.private_within.contains_key(&sym)
        {
            return None;
        }
        let class_owner = self.u.symbol(class).owner?;
        let constructors = self.u.decls_named(class, nme::CONSTRUCTOR);
        if constructors.len() != 1 || !self.is_empty_package(class_owner) || self.is_trait_or_object(class) {
            return None;
        }
        if self.u.class_symbol(prefix) != Some(class) || self.is_selectable(sym, prefix, ctx) {
            return None;
        }
        if self.enclosing_sub_class(sym, ctx).is_some_and(|sub| sub != class) {
            return None;
        }

        let name = self.u.symbol(class).name.clone();
        let from = self.enclosing_class(ctx.owner)?;
        let from = self.shown_class(from);
        let pre = self.u.show_user(prefix);
        Some(self.error(id, super::errors::private_constructor(&name, &pre, &from)))
    }

    /// Whether class `c` is a trait or an object's class.
    fn is_trait_or_object(&self, c: SymbolId) -> bool {
        self.u.is_trait(c) || self.u.is_module_class(c)
    }
}
