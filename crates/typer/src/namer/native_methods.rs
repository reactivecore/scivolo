// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! Methods annotated `@native`: compiled for the JVM only, checked as dotty's `checkWellFormed`.

use crate::typer::Typer;
use crate::typer::errors::message;
use syntax::ast::NodeId;
use syntax::diag::ErrorMessageId::{NativeMembersMayNotHaveImplementation, TraitMayNotDefineNativeMethod};
use tasty::SymbolId;

impl Typer<'_> {
    /// Checks `@native` annotation `annot` of definition `tree` of `sym`: refuses it unless the
    /// JVM is the target, else reports at the name a member with a body (E066) or of a trait
    /// (E159); returns whether the annotation is kept.
    pub fn check_native(&mut self, sym: SymbolId, tree: NodeId, annot: NodeId) -> bool {
        if !self.u.targets_jvm() {
            self.unsupported_text(annot, format!("annotation @{}", tasty::defn::NATIVE_ANNOT));
            return false;
        }
        let at = self.ast.span(tree).focus();
        let owner = self.u.symbol(sym).owner;
        if !self.u.is_deferred(sym) {
            let text = "@native members may not have an implementation".to_owned();
            self.error_at(at, message(NativeMembersMayNotHaveImplementation, "Syntax", false, text));
        } else if owner.is_some_and(|o| self.u.is_trait(o)) {
            let text = "A trait cannot define a @native method.".to_owned();
            self.error_at(at, message(TraitMayNotDefineNativeMethod, "Syntax", false, text));
        }
        true
    }
}
