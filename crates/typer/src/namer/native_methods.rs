// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//! Methods annotated `@native`: compiled for the JVM only, checked as dotty's `checkWellFormed`.

use super::modifier_errors::Modified;
use crate::typer::Typer;
use crate::typer::errors::message;
use syntax::ast::flags::{self as f, FlagSet};
use syntax::ast::{NodeId, Tree};
use syntax::diag::ErrorMessageId::{NativeMembersMayNotHaveImplementation, TraitMayNotDefineNativeMethod};
use tasty::defn::NATIVE_ANNOT;
use tasty::{Kind, SymbolId};

/// A declaration of a term without a body whose checks as a declaration wait for its
/// annotations, as `@native` leaves them out.
#[derive(Clone)]
pub struct AwaitingAnnotations {
    name: String,
    kind: Kind,
    owner: SymbolId,
    flags: FlagSet,
}

impl Typer<'_> {
    /// Checks annotation `annot` of class `class` (a full name) on definition `tree` of `sym`; returns
    /// whether it is kept. `@native` is refused unless the JVM is the target; there, a member with
    /// a body (E066) or of a trait (E159) is reported at its name.
    pub fn check_native(&mut self, sym: SymbolId, tree: NodeId, annot: NodeId, class: &str) -> bool {
        if class != NATIVE_ANNOT {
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

    /// Keeps declaration `tree` of term `d` without a body for `check_awaiting_declaration` if
    /// it has annotations; returns whether it does: dotty checks no declaration annotated
    /// `@native` for its owner or its modifiers (`checkWellFormed`).
    pub fn await_annotations(&mut self, tree: NodeId, d: &Modified) -> bool {
        if !d.kind.is_term() || !d.flags.is(f::DEFERRED) || d.flags.is(f::TERM_PARAM) {
            return false;
        }
        let (Tree::ValDef { mods, .. } | Tree::DefDef { mods, .. }) = *self.ast.tree(tree) else {
            return false;
        };
        if self.ast.items(self.ast.modifiers(mods).annotations).is_empty() {
            return false;
        }
        let awaiting =
            AwaitingAnnotations { name: d.name.to_owned(), kind: d.kind, owner: d.owner, flags: d.flags };
        self.syms.awaiting_annotations.insert(tree, awaiting);
        true
    }

    /// Checks declaration `tree` kept by `await_annotations` as `check_declared_modifiers` does,
    /// unless one of its annotations is `@native`.
    pub fn check_awaiting_declaration(&mut self, tree: NodeId, native: bool) {
        let Some(d) = self.syms.awaiting_annotations.remove(&tree) else { return };
        if !native {
            let at = self.ast.span(tree).focus();
            self.check_declared_modifiers(
                at,
                &Modified { name: &d.name, kind: d.kind, owner: d.owner, flags: d.flags },
            );
        }
    }
}
