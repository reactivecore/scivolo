// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/RefChecks.scala
//! The check for unimplemented members, which waits for the class's macro annotations.

use super::super::Typer;
use super::OverrideChecks;
use tasty::tags::{ABSTRACT, TRAIT};
use tasty::{SymbolId, Universe};

impl Typer<'_> {
    /// Checks the classes with macro annotations on them or their declarations for unimplemented
    /// members, as dotty's `RefChecks` does after `MacroAnnotations`.
    pub fn check_macro_annotated(&mut self) {
        for checks in std::mem::take(&mut self.waiting_overrides.macro_annotated) {
            if !self.diags.has_errors() {
                checks.report_unimplemented(self, true, true);
            }
        }
    }
}

impl OverrideChecks {
    /// Reports the abstract members a concrete class leaves unimplemented, once its macro
    /// annotations expanded if it has one.
    pub fn unimplemented_members(self, t: &mut Typer<'_>) {
        let class = t.u.symbol(self.cls);
        if class.flags.has(ABSTRACT) || class.flags.has(TRAIT) {
            return;
        }
        if has_macro_annotation(t.u, self.cls) {
            return match t.macros {
                Some(_) => t.waiting_overrides.macro_annotated.push(self),
                None => t.unsupported_at(self.span, "macro call"),
            };
        }
        self.report_unimplemented(t, false, false);
    }
}

/// Whether `cls` or one of its declarations has a macro annotation.
fn has_macro_annotation(u: &mut Universe, cls: SymbolId) -> bool {
    let base = u.class_ref("scala.annotation.MacroAnnotation");
    let Some(base) = u.class_symbol(base) else {
        return false;
    };
    let mut annotated = u.symbol(cls).decls.clone();
    annotated.push(cls);
    let annotations: Vec<_> = annotated.into_iter().flat_map(|s| u.annotations(s).to_vec()).collect();
    annotations.into_iter().any(|a| u.derives_from(a, base))
}
