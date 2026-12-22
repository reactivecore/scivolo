// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/FirstTransform.scala
//! The warning on an anonymous class in the body of an inline method.

use super::Typer;
use names::nme;
use syntax::ast::Span;
use syntax::diag::{ErrorMessageId, Message};
use tasty::tags::INLINE;
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Warns at `span`, the definition of class `cls`, if it is anonymous and owned by an inline
    /// method, as `inline given S = new S { def s = "" }` (dotty's `transformTypeDef` of
    /// `FirstTransform`, E197).
    pub fn check_inlined_anon_class(&mut self, cls: SymbolId, span: Span) {
        if !span.exists() || !self.u.is_class(cls) || self.u.symbol(cls).name != nme::ANON_CLASS {
            return;
        }
        let mut owner = self.u.symbol(cls).owner;
        while let Some(o) = owner {
            let s = self.u.symbol(o);
            if s.kind == Kind::Def && s.flags.has(INLINE) {
                let text = "New anonymous class definition will be duplicated at each inline site";
                let msg = Message::of_kind(ErrorMessageId::InlinedAnonClassWarning, "Potential Issue", text);
                self.diags.warning_at(span.start(), span.end(), span.point(), msg);
                return;
            }
            owner = s.owner;
        }
    }
}
