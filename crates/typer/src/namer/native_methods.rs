// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! Methods annotated `@native`: compiled for the JVM only, checked as dotty's `checkWellFormed`.

use crate::typer::Typer;
use crate::typer::errors::message;
use syntax::ast::{NodeId, Tree};
use syntax::diag::ErrorMessageId::{NativeMembersMayNotHaveImplementation, TraitMayNotDefineNativeMethod};
use tasty::SymbolId;
use tasty::defn::NATIVE_ANNOT;

/// The simple name of `scala.native`.
const NATIVE: &str = "native";

impl Typer<'_> {
    /// Checks annotation `annot` of class `class` (a full name) on definition `tree` of `sym`; returns
    /// whether it is kept. `@native` is refused unless the JVM is the target; there, a member with
    /// a body (E066) or of a trait (E159) is reported at its name. A declaration whose annotation
    /// is written `native` but is another class is refused, as `written_native` left its checks
    /// out.
    pub fn check_native(&mut self, sym: SymbolId, tree: NodeId, annot: NodeId, class: &str) -> bool {
        if class != NATIVE_ANNOT {
            if self.u.is_deferred(sym) && self.is_written_native(annot) {
                self.unsupported_text(annot, format!("a declaration annotated with another `{NATIVE}`"));
                return false;
            }
            return true;
        }
        if !self.u.targets_jvm() {
            self.unsupported_text(annot, format!("annotation @{NATIVE_ANNOT}"));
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

    /// Whether an annotation of definition `tree` is written as a class named `native`, before
    /// the annotations are resolved: dotty checks no declaration annotated `@native` for its owner
    /// or its modifiers (`checkWellFormed`).
    pub fn written_native(&self, tree: NodeId) -> bool {
        let (Tree::ValDef { mods, .. } | Tree::DefDef { mods, .. }) = *self.ast.tree(tree) else {
            return false;
        };
        self.ast.items(self.ast.modifiers(mods).annotations).iter().any(|&a| self.is_written_native(a))
    }

    /// Whether annotation `annot` is written as a class named `native`.
    fn is_written_native(&self, annot: NodeId) -> bool {
        let mut t = annot;
        while let Tree::Apply { fun: inner, .. }
        | Tree::TypeApply { fun: inner, .. }
        | Tree::Select { qualifier: inner, .. } = *self.ast.tree(t)
        {
            t = inner;
        }
        let Tree::New { tpt } = *self.ast.tree(t) else { return false };
        match *self.ast.tree(tpt) {
            Tree::Ident { name } | Tree::Select { name, .. } => self.text(name.name) == NATIVE,
            _ => false,
        }
    }
}
