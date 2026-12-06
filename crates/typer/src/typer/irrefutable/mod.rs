// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Checking.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Selectors of pattern definitions and generators, ascribed `@RuntimeChecked`, and their
//! refutable patterns (dotty's `typedMatch` rewrite, `Checking.checkIrrefutable`).

mod check;
mod warnings;

use super::Typer;
use super::refusal::Refusal;
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::Span;
use syntax::config::{Migration, Severity, SourceVersion};
use tasty::{Type, TypeId, Universe};

pub use crate::defn::UNCHECKED;
/// The annotation `x.runtimeChecked` gives a selector, matched at run time without a warning.
const RUNTIME_CHECKED: &str = "scala.annotation.internal.RuntimeChecked";

/// Why a pattern may not match its selector.
pub enum Refutable {
    /// The pattern's type, of the pattern tree, is narrower than the selector's type.
    NonConforming(TNodeId, TypeId),
    /// The extractor pattern's extractor may not match.
    Extractor(TNodeId),
    /// The expected types of an extractor's patterns are unknown.
    Unknown,
}

impl Typer<'_> {
    /// Ascribes `@RuntimeChecked`, over the selector as written at `written`, to selector `sel` of
    /// a pattern definition (`pat_def`), as `val Some(x) = opt`, or of a generator whose pattern
    /// is `pat`, unless annotated so or `@unchecked`; warns about a refutable `pat` in a
    /// definition from Scala 3.2, reports one in a generator as an error from Scala 3.4. Refuses a
    /// refutable pattern in a generator before 3.4, which filters, and an otherwise annotated
    /// selector.
    pub fn runtime_checked(
        &mut self,
        (sel, written): (TNodeId, Span),
        pat: TNodeId,
        pat_def: bool,
    ) -> Result<TNodeId, Refusal> {
        let sel_tpe = self.tpd.tpe(sel);
        let sel_tpe = self.zonk(sel_tpe);
        if has_annotation(self.u, sel_tpe, UNCHECKED) || has_annotation(self.u, sel_tpe, RUNTIME_CHECKED) {
            return Ok(sel);
        }
        if self.u.annotated(sel_tpe).is_some() {
            return Err(Refusal::gap("annotated selector of a pattern definition"));
        }
        let checked = self.source_version.is_at_least(SourceVersion::V3_2);
        if checked && let Err(reason) = check::check_irrefutable(self, pat, sel_tpe) {
            let severity = Migration::ForComprehensionPatternWithoutCase.severity(self.source_version);
            let filtered = !pat_def && severity != Some(Severity::Error);
            if filtered || matches!(reason, Refutable::Unknown) {
                return Err(Refusal::gap(if pat_def {
                    "refutable pattern definition"
                } else {
                    "refutable pattern in a generator"
                }));
            }
            warnings::warn_refutable(self, reason, sel, pat_def)?;
        }

        let annot = self
            .resolve_full_name(RUNTIME_CHECKED, true)
            .ok_or(Refusal::gap("RuntimeChecked missing from the library"))?;
        let annot = crate::defn::type_ref(self.u, annot);
        let widened = self.u.widen(sel_tpe);
        let tpe = self.u.intern_type(Type::Annotated(widened, annot));
        let span = self.tpd.span(sel);
        let tpt = self.type_tree(tpe, span.end_pos(), true);
        self.tpd.set_annotation_span(tpt, written);
        Ok(self.tpd.node(T::Typed { expr: sel, tpt }, span.to_synthetic(), Some(tpe), None))
    }
}

/// Whether `t` or a type it annotates carries annotation class `name`.
fn has_annotation(u: &mut Universe, t: TypeId, name: &str) -> bool {
    let Some((inner, annot)) = u.annotated(t) else { return false };
    u.is_class_named(annot, name) || has_annotation(u, inner, name)
}
