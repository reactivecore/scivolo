// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Synthesizer.scala
//! The errors of a mirror dotty fails to synthesize (the `withErrors` of its `productMirror` and
//! `sumMirror`), as its message lists them.

use super::MirrorSynthesis;
use super::formal::{MirrorFormal, MirrorKind};
use super::sources::MirrorSource;
use super::sum::sum_companion;
use super::why_not::{MirrorSite, Why, described, why_not_product, why_not_sum};
use crate::ctx::Ctx;
use crate::typer::Typer;
use crate::typer::small_tuples::tuple_class_args;
use syntax::ast::Span;
use tasty::{Type, TypeId};

/// The outcome of one kind of mirror: made, failed for a reason, or failed in words we lack.
enum Outcome {
    Made,
    Failed(String),
    Unworded,
}

impl Typer<'_> {
    /// The errors dotty reports for the mirror `pt` asks for at `at` in `ctx` if it synthesizes
    /// none: for `Mirror.Of[T]` those of the product and the sum mirror, for `Mirror.ProductOf[T]`
    /// or `Mirror.SumOf[T]` that of the one asked for, as `class Foo is not a generic product
    /// because it is not a case class`. `None` if `pt` is no mirror type, a mirror exists, or
    /// dotty words an error otherwise (a child invisible from the call site, a term reference, a
    /// match type).
    pub fn mirror_failure(&mut self, pt: TypeId, at: Span, ctx: Ctx) -> Option<Vec<String>> {
        let mut formal = MirrorFormal::of(self.u, pt)?;
        formal.mirrored = self.fully_defined_as(formal.mirrored, true).ok()?;
        let synthesis = MirrorSynthesis { formal, at, ctx };
        let source = MirrorSource::of(self, formal.mirrored).ok()?;
        let product = || matches!(formal.kind, MirrorKind::Product | MirrorKind::Any);
        let sum = || matches!(formal.kind, MirrorKind::Sum | MirrorKind::Any);
        let mut errors = Vec::new();
        if product() {
            match synthesis.product_outcome(self, source.as_ref())? {
                Outcome::Made => return None,
                Outcome::Failed(e) => errors.push(e),
                Outcome::Unworded => return None,
            }
        }
        if sum() {
            match synthesis.sum_outcome(self, source.as_ref())? {
                Outcome::Made => return None,
                Outcome::Failed(e) => errors.push(e),
                Outcome::Unworded => return None,
            }
        }
        Some(errors)
    }
}

impl MirrorSynthesis {
    /// The outcome of the product mirror of `source`, `None` for a source we do not word.
    fn product_outcome(self, t: &mut Typer<'_>, source: Option<&MirrorSource>) -> Option<Outcome> {
        let Some(source) = source else { return self.type_error(t, "product") };
        let MirrorSource::Class(_, cls) = *source else { return Some(Outcome::Made) };
        if tuple_class_args(t.u, self.formal.mirrored).is_some_and(|a| !a.is_empty()) {
            return Some(Outcome::Made);
        }
        Some(match why_not_product(t, cls, self.ctx.owner) {
            Why::Generic => Outcome::Made,
            Why::Not(r) => {
                Outcome::Failed(format!("{} is not a generic product because {r}", described(t, cls)))
            }
            Why::Unworded => Outcome::Unworded,
        })
    }

    /// The outcome of the sum mirror of `source`, `None` for a source we do not word.
    fn sum_outcome(self, t: &mut Typer<'_>, source: Option<&MirrorSource>) -> Option<Outcome> {
        let Some(source) = source else { return self.type_error(t, "sum") };
        let MirrorSource::Class(pre, cls) = *source else { return None };
        let companion = sum_companion(t, cls).is_some();
        let site = MirrorSite { owner: self.ctx.owner, pre, companion };
        Some(match why_not_sum(t, cls, site).ok()? {
            Why::Generic => Outcome::Made,
            Why::Not(r) => Outcome::Failed(format!("{} is not a generic sum because {r}", described(t, cls))),
            Why::Unworded => Outcome::Unworded,
        })
    }

    /// The error of a mirrored type that reduces to no source: a union, or an intersection of
    /// unrelated classes, as the whole mirrored type (dotty's `MirrorSource.reduce`).
    fn type_error(self, t: &mut Typer<'_>, generic: &str) -> Option<Outcome> {
        let mirrored = self.formal.mirrored;
        let shown = t.message_text(mirrored)?;
        let why = match *t.u.ty(mirrored) {
            Type::Or(..) => format!("its subpart `{shown}` is a top-level union type."),
            Type::And(l, r) => {
                let (Ok(Some(MirrorSource::Class(_, a))), Ok(Some(MirrorSource::Class(_, b)))) =
                    (MirrorSource::of(t, l), MirrorSource::of(t, r))
                else {
                    return None;
                };
                let (a, b) = (described(t, a), described(t, b));
                format!("its subpart `{shown}` is an intersection of unrelated definitions {a} and {b}.")
            }
            _ => return None,
        };
        Some(Outcome::Failed(format!("type `{shown}` is not a generic {generic} because {why}")))
    }
}
