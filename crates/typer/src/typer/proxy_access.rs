// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/NamerOps.scala

use super::Typer;
use crate::ctx::Ctx;
use tasty::SymbolId;
use tasty::tags::{PRIVATE, PROTECTED, PROTECTEDqualified};

impl Typer<'_> {
    /// Tells whether `ctx` may use the constructor proxies that class `class` gets in its
    /// companion object of class `module_class`: from within `q` for a `private[q] class`, from
    /// within the two for a `protected class` with a public companion (dotty's
    /// `addConstructorApplies`).
    pub fn companion_proxies_accessible(
        &mut self,
        class: SymbolId,
        module_class: SymbolId,
        ctx: Ctx,
    ) -> bool {
        let protected = |t: &Self, s| {
            let flags = t.u.symbol(s).flags;
            flags.has(PROTECTED) || flags.has(PROTECTEDqualified)
        };
        if self.u.symbol(class).flags.has(PRIVATE) {
            return true;
        }
        let Some(boundary) = self.access_boundary(class) else { return true };
        let qualified = self.u.symbol(class).owner != Some(boundary);
        if qualified || !protected(self, class) {
            return self.is_within_boundary(class, ctx);
        }
        protected(self, module_class)
            || std::iter::successors(Some(ctx.owner), |&s| self.u.symbol(s).owner)
                .any(|s| s == module_class || s == class)
    }
}
