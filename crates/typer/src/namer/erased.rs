// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Values made erased by their type: those of a class deriving from `scala.compiletime.Erased`
//! (dotty's `typedValDef`, `checkErasedOK`).

use crate::typer::Typer;
use crate::typer::errors::message;
use syntax::ast::flags as f;
use syntax::ast::{NodeId, Tree};
use syntax::diag::ErrorMessageId::IllegalErasedDef;
use tasty::{SymbolId, TypeId};

impl Typer<'_> {
    /// Whether `t` is a type of a class deriving from `scala.compiletime.Erased`, its alias and
    /// class completed.
    pub fn derives_erased_class(&mut self, t: TypeId) -> bool {
        self.completing_types(|typer| typer.refers_to_erased_class(t))
    }

    /// `derives_erased_class` by the definitions completed so far.
    fn refers_to_erased_class(&mut self, t: TypeId) -> bool {
        let erased = self.resolve_full_name("scala.compiletime.Erased", true);
        erased.zip(self.u.class_symbol(t)).is_some_and(|(e, c)| self.u.derives_from(c, e))
    }

    /// Flags value or parameter `s` of definition `tree` erased if its type `info` derives from
    /// `scala.compiletime.Erased`; a given loses its implied laziness.
    pub fn mark_erased_by_type(&mut self, s: SymbolId, tree: NodeId, info: TypeId) {
        let Some(&flags) = self.syms.flags.get(&s) else { return };
        if flags.is(f::MODULE) || flags.is(f::ERASED) || !self.refers_to_erased_class(info) {
            return;
        }
        let explicit_lazy = match *self.ast.tree(tree) {
            Tree::ValDef { mods, .. } => {
                self.ast.modifiers(mods).mods.iter().any(|m| m.kind.flags().is(f::LAZY))
            }
            _ => false,
        };
        let flags = if flags.is(f::GIVEN) && !explicit_lazy { flags.and_not(f::LAZY) } else { flags };
        if flags.is_one_of(f::MUTABLE.or(f::LAZY)) {
            let shown = self.syms.described(self.u, s);
            let text = format!(
                "{shown} is implicitly `erased` since its type extends trait `compiletime.Erased`.\nBut `erased` \
                 is not allowed for this kind of definition."
            );
            let at = self.ast.span(tree).focus();
            return self.error_at(at, message(IllegalErasedDef, "Type", true, text));
        }
        self.syms.set_flags(self.u, s, flags.or(f::ERASED));
    }
}
