//! Definitions outside the subset as far as inlining goes.

use crate::typer::{Refusal, Typer};
use syntax::ast::flags::{self as f, FlagSet};
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Whether a definition with the dotty flags `flags` of its modifiers in `owner` is a Scala 2
    /// macro its owner's scope does not hold (dotty's `isScala2MacroInScala3`).
    pub fn is_scala2_macro_in_scala3(&self, owner: SymbolId, flags: FlagSet) -> bool {
        flags.is(f::MACRO) && !flags.is(f::INLINE) && self.u.full_name(owner) != tasty::defn::STRING_CONTEXT
    }

    /// What about a definition of `kind` with `flags` in `owner` is outside the subset as far as
    /// inlining goes: case classes in an inline method and nested inline methods.
    pub fn inline_problem(&self, kind: Kind, owner: SymbolId, flags: FlagSet) -> Option<Refusal> {
        let mut outer = Some(owner);
        let mut nested = false;
        while let Some(o) = outer {
            let s = self.u.symbol(o);
            nested |= s.kind == Kind::Def && s.flags.has(tasty::tags::INLINE);
            outer = s.owner;
        }
        if nested && kind == Kind::Class && flags.is(f::CASE) {
            return Some("case class defined in an inline method".into());
        }
        let inline = flags.is(f::INLINE) && nested && kind == Kind::Def;
        inline.then(|| Refusal::gap("inline definition nested in an inline method"))
    }
}
