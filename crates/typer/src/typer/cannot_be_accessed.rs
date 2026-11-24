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

/// How dotty shows the class of the top-level definitions of the empty package.
const TOP_LEVEL_OF_EMPTY: &str = "the top-level definitions in package <empty>";

impl Typer<'_> {
    /// Reports `CannotBeAccessed` for selection `id` of `sym` through `prefix` in `ctx`, if `sym`
    /// is the only constructor of a class of the empty package, private but not `private[C]`, and
    /// inaccessible there, outside its subclasses: `new L(x)` of `class L private[this] (x: Long)`
    /// in object `L`. `None` for another member, where it is accessible, or from an anonymous
    /// class.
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
        let from = self.shown_from(from)?;
        let pre = self.u.show_user(prefix);
        Some(self.error(id, super::errors::private_constructor(&name, &pre, &from)))
    }

    /// Class `c` of the empty package as dotty shows where an access is from: `object Q`, `the
    /// top-level definitions in package <empty>`; `None` for an anonymous class.
    fn shown_from(&self, c: SymbolId) -> Option<String> {
        let owner = self.u.symbol(c).owner?;
        if self.u.is_package_object(c) {
            return self.is_empty_package(owner).then(|| TOP_LEVEL_OF_EMPTY.to_owned());
        }
        let name = &self.u.symbol(c).name;
        let name = if self.u.is_module_class(c) { name.strip_suffix('$').unwrap_or(name) } else { name };
        (!name.contains('$')).then(|| self.shown_class(c))
    }

    /// Whether class `c` is a trait or an object's class.
    fn is_trait_or_object(&self, c: SymbolId) -> bool {
        self.u.is_trait(c) || self.u.is_module_class(c)
    }
}
