// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! `Term.betaReduce` of `quotes.reflect`: the inlining's beta reduction, run without a typer.

use super::{
    AnnotationCall, CheckedErrors, Copies, Expanded, Host, ImportSelector, Inlining, Lent, MacroCall,
    MacroError, Reflect,
};
use crate::ctx::{Ctx, Level};
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::Refusal;
use syntax::ast::Span;
use syntax::names::FreshNames;
use tasty::{SymbolId, TypeId};

/// The host of a reduction or copy, which searches no implicits and expands no macros, and lists
/// what it copies.
#[derive(Default)]
pub struct NoHost {
    pub copied: Copies,
}

impl Host for NoHost {
    fn call_ctx(&self, _: TNodeId) -> Option<Ctx> {
        None
    }

    fn within(&mut self, ctx: Ctx, _: Level) -> Ctx {
        ctx
    }

    fn within_import(&mut self, ctx: Ctx, _: (TypeId, TNodeId), _: Vec<ImportSelector>) -> Ctx {
        ctx
    }

    fn copied_call(&mut self, original: TNodeId, copy: TNodeId) {
        self.copied.trees.push((original, copy));
    }

    fn summon(
        &mut self,
        _: Lent<'_>,
        _: (TypeId, &[SymbolId]),
        _: Span,
        _: (Ctx, bool),
    ) -> Result<Option<TNodeId>, Refusal> {
        Err(Refusal::gap("an implicit search in Term.betaReduce"))
    }

    fn missing_summoned(&mut self, _: Lent<'_>, _: TypeId, _: (Span, Span), _: Ctx) -> bool {
        false
    }

    fn this_call_hides_implicits(&mut self, _: Lent<'_>, _: Ctx) -> Result<bool, Refusal> {
        Ok(false)
    }

    fn check_access(
        &mut self,
        _: Lent<'_>,
        _: (SymbolId, TypeId),
        _: Ctx,
        _: (Span, Span),
    ) -> Result<(), Refusal> {
        Ok(())
    }

    fn error(&mut self, _: Span, _: String) {}

    fn conformed_arg(&mut self, _: Lent<'_>, _: TNodeId, _: TypeId) -> Option<TNodeId> {
        None
    }

    fn with_poly_args(&mut self, _: Lent<'_>, _: TNodeId, _: &[TypeId]) -> Result<(), Refusal> {
        Ok(())
    }

    fn macro_vararg(&mut self, _: Lent<'_>, arg: TNodeId, _: TypeId, _: Option<SymbolId>) -> TNodeId {
        arg
    }

    fn inlined_error(&mut self, _: Span, _: Span, _: syntax::diag::Message) {}

    fn warning(&mut self, _: Span, _: String, _: Span, _: Option<&[Span]>) {}

    fn has_errors(&self) -> bool {
        false
    }

    fn file_of(&self, _: Span) -> usize {
        0
    }

    fn source_line(&self, _: Span) -> Option<(String, usize)> {
        None
    }

    fn error_count(&self) -> (usize, usize) {
        (0, 0)
    }

    fn errors_reported(&self, _: usize) -> usize {
        0
    }

    fn errors_since(&mut self, _: (usize, usize)) -> CheckedErrors {
        Some(Vec::new())
    }

    fn typed_code(&mut self, _: Lent<'_>, _: &str, _: (Ctx, Span)) -> Result<TNodeId, CheckedErrors> {
        Err(None)
    }

    fn inline_def(&mut self, _: Lent<'_>, _: SymbolId) -> Result<Option<TNodeId>, Refusal> {
        Ok(None)
    }

    fn expand_macro(&mut self, _: Lent<'_>, _: &MacroCall) -> Result<Expanded, MacroError> {
        Err(MacroError::Unsupported(Refusal::gap("a macro call in Term.betaReduce").into()))
    }

    fn annotations(&self, _: SymbolId) -> Vec<TNodeId> {
        Vec::new()
    }

    fn copied_symbol(&mut self, s: SymbolId, copy: SymbolId) {
        self.copied.symbols.push((s, copy));
    }

    fn expand_annotation(&mut self, _: Lent<'_>, _: &AnnotationCall) -> Result<Expanded, MacroError> {
        Err(MacroError::Unsupported(Refusal::gap("a macro annotation in Term.betaReduce").into()))
    }
}

impl Reflect<'_> {
    /// `Term.betaReduce(t)`, the reduced trees owned by `owner`: `t` through empty blocks and
    /// inlined trees without bindings reduced, `None` if it is not a closure's application.
    pub fn beta_reduce(&mut self, t: TNodeId, owner: SymbolId) -> Result<Option<TNodeId>, Refusal> {
        match *self.tpd.tree(t) {
            T::Block { stats, expr } if stats.is_empty() => return self.beta_reduce(expr, owner),
            T::Inlined { bindings, expansion, .. } if bindings.is_empty() => {
                return self.beta_reduce(expansion, owner);
            }
            _ => {}
        }
        let mut fresh = FreshNames::default();
        let mut host = NoHost::default();
        let mut i =
            Inlining::new((&mut *self.u, &mut *self.tpd), (&mut *self.names, &mut fresh), &mut host, false);
        let reduced = i.beta_reduce(t, owner).map_err(|e| e.refusal)?;
        Ok((reduced != t).then_some(reduced))
    }
}
