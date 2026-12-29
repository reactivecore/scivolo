//! What an expansion asks of the typer it runs in: the context of a call, implicit arguments,
//! errors (dotty's `Inliner` working in the context of the call).

use super::local_implicits::Scope;
use super::{
    AnnotationCall, AroundSearch, CheckedCall, Expanded, Inlining, MacroCall, MacroError, OverloadedCall,
    Reports, Unsupported,
};
use crate::ctx::{self, Ctx};
use crate::tpd::{TNodeId, Tpd, Tree as T};
use crate::typer::{NOT_FOUND, Refusal, RefusalMark};
use syntax::ast::Span;
use syntax::diag::{Level, Message};
use syntax::names::{FreshNames, Names};
use tasty::{Kind, SymbolId, TypeId, Universe};

const ABORTED: &str = "Macro expansion was aborted by the macro without any errors reported. Macros should issue \
                       errors to end-users when aborting a macro expansion with StopMacroExpansion.";

/// The trees and tables an expansion works on, lent back to the typer for a search.
pub type Lent<'l> = (&'l mut Universe, &'l mut Tpd, &'l mut Names, &'l mut FreshNames);

/// The errors of the code of `typeChecks` in the order reported; `None` if one has no position in
/// the code or the list may lack one.
pub type CheckedErrors = Option<Vec<super::CodeError>>;

/// An import selector: the name it imports (empty for `given`), the name it is visible as (`_`
/// for none), and the bound of a `given T`.
pub type ImportSelector = (String, String, Option<TNodeId>);

pub trait Host {
    /// How many inline calls may expand one inside another (`-Xmax-inlines`).
    fn max_inlines(&self) -> u32 {
        syntax::config::MAX_INLINES
    }
    /// Whether the file of the code at `at` is compiled with `-Xcheck-macros`.
    fn check_macros(&self, _at: Span) -> bool {
        false
    }
    /// Lists the values and methods whose inferred type is being typed (dotty's symbols whose
    /// completion is in progress).
    fn completing(&self) -> Vec<SymbolId> {
        Vec::new()
    }
    /// Gets the call of `typeChecks` whose code is typed or expanded, empty for none.
    fn checked_call(&self) -> CheckedCall {
        CheckedCall::default()
    }
    /// Sets `checked_call` to `call` and returns the one before.
    fn set_checked_call(&mut self, call: CheckedCall) -> CheckedCall {
        call
    }
    /// The context of inline call `call`, outside an inline method, as the typer recorded it.
    fn call_ctx(&self, call: TNodeId) -> Option<Ctx>;
    /// `ctx` inside `level`: a scope of locals by name, or the members of a class.
    fn within(&mut self, ctx: Ctx, level: ctx::Level) -> Ctx;
    /// Makes the context of dotty's inlining phase where the typer's is `ctx`, without the names of
    /// parameters and local definitions that are no givens or implicits.
    fn inlining_phase_ctx(&mut self, _lent: Lent<'_>, ctx: Ctx) -> Ctx {
        ctx
    }
    /// `ctx` inside an import of typed path `expr` of type `qual`, of selectors `(name, rename,
    /// bound)`.
    fn within_import(
        &mut self,
        ctx: Ctx,
        qual_expr: (TypeId, TNodeId),
        selectors: Vec<ImportSelector>,
    ) -> Ctx;
    /// Gives `copy` the context of call or sequence literal with spreads `original`, if it has one,
    /// and records it as a quote's body if `original` is one whose annotations are not recorded.
    fn copied_call(&mut self, original: TNodeId, copy: TNodeId);
    /// For `search` `(pt, ignored)` and `in_ctx` `(ctx, force)`, an implicit argument of type `pt`
    /// at `at` in `ctx`, its type variables instantiated if `force`, else only those the search
    /// made, candidates `ignored` left out (dotty's `inferImplicitArg`); `Ok(None)` if no candidate
    /// fits. Fails for a product mirror of other elements, an error with dotty.
    fn summon(
        &mut self,
        lent: Lent<'_>,
        search: (TypeId, &[SymbolId]),
        at: Span,
        in_ctx: (Ctx, bool),
    ) -> Result<Option<TNodeId>, Refusal>;
    /// Explains why the last `summon`, of type `_pt`, failed, `_ambiguous` or finding nothing
    /// (dotty's `SearchFailureType.explanation`); empty for a host that finds nothing.
    fn search_explanation(&mut self, _lent: Lent<'_>, _pt: TypeId, _ambiguous: bool) -> String {
        String::new()
    }
    /// Reports dotty's `MissingImplicitArgument` (E172) for `summonInline[pt]` that found nothing
    /// in `ctx`, at `at` about inlined code at `inner`: dotty's text where it is known, else
    /// plain words that `typeCheckErrors` does not list; false, reporting nothing, where a
    /// `derives` clause may give an instance the search did not see.
    fn missing_summoned(&mut self, lent: Lent<'_>, pt: TypeId, at_inner: (Span, Span), ctx: Ctx) -> bool;
    /// Whether `ctx` is in `this(...)` arguments of a class whose body has implicits they do not
    /// see.
    fn this_call_hides_implicits(&mut self, lent: Lent<'_>, ctx: Ctx) -> Result<bool, Refusal>;
    /// Reports at `spans.0`, about inlined code at `spans.1`, that `selected.0` selected through
    /// prefix `selected.1` is not accessible in `ctx`, if it is not; refused where the message is
    /// not known.
    fn check_access(
        &mut self,
        lent: Lent<'_>,
        selected: (SymbolId, TypeId),
        ctx: Ctx,
        spans: (Span, Span),
    ) -> Result<(), Refusal>;
    /// Reports error `msg` at `at`.
    fn error(&mut self, at: Span, msg: String);
    /// Converts argument, right-hand side or condition `arg` of a macro's result to `required`: a
    /// constant that converts (`1` to `1L`), any value for `Unit` to `{ arg; () }`; else reports
    /// dotty's `TypeMismatch` (E007) at it.
    fn conformed_arg(&mut self, lent: Lent<'_>, arg: TNodeId, required: TypeId) -> Option<TNodeId>;
    /// Applies each polymorphic argument of application `apply` in a macro's result to type
    /// arguments inferred from its formal type in `formals` (dotty's `adaptNoArgs` of a
    /// `PolyType`); refused where one is still a method.
    fn with_poly_args(&mut self, lent: Lent<'_>, apply: TNodeId, formals: &[TypeId]) -> Result<(), Refusal>;
    /// Wraps argument `arg` of a macro's call of `meth`, one element of its repeated parameter of
    /// type `param`, into a sequence literal (dotty's `makeVarArg`).
    fn macro_vararg(
        &mut self,
        lent: Lent<'_>,
        arg: TNodeId,
        param: TypeId,
        meth: Option<SymbolId>,
    ) -> TNodeId;
    /// Reports error `msg` at `at` about inlined code at `inner`, which hides later ones there.
    fn inlined_error(&mut self, at: Span, inner: Span, msg: Message);
    /// Reports warning `msg` at `at`, of the expansion of the outermost inline call at `call`; a
    /// `@nowarn` silences it by enclosing one of `nowarn_at` if given, else `at`. The first of
    /// `nowarn_at`, the position in inlined code, hides later diagnostics there.
    fn warning(&mut self, at: Span, msg: String, call: Span, nowarn_at: Option<&[Span]>);
    /// Whether an error has been reported.
    fn has_errors(&self) -> bool;
    /// Determines the index of the file of the unit that `at` is in.
    fn file_of(&self, at: Span) -> usize;
    /// Whether the bodies of the file of the unit that `at` is in are left out (`stubbed_bodies`).
    fn lacks_bodies(&self, _at: Span) -> bool {
        false
    }
    /// Determines the line of the source file of the unit that the point of `at` is in, without
    /// its line end, and the column of the point; `None` without that source.
    fn source_line(&self, at: Span) -> Option<(String, usize)>;
    /// How many diagnostics and errors of expansions have been reported (for `typeChecks`).
    fn error_count(&self) -> (usize, usize);
    /// Counts the errors among the diagnostics reported after the first `from`.
    fn errors_reported(&self, from: usize) -> usize;
    /// Reports the errors since `mark` again, in their order.
    fn repeat_errors(&mut self, _mark: (usize, usize)) {}
    /// The errors reported since `mark`, which it takes back.
    fn errors_since(&mut self, mark: (usize, usize)) -> CheckedErrors;
    /// Statements `code` parsed and typed as a block in `ctx` under the settings of the file of the
    /// call at `at`, a refusal in them at the call and never reported as an error, or the errors
    /// that reports (dotty's `Inlines.Intrinsics.compileForErrors` up to the typer).
    fn typed_code(
        &mut self,
        lent: Lent<'_>,
        code: &str,
        in_call: (Ctx, Span),
    ) -> Result<TNodeId, CheckedErrors>;
    /// The typed definition of inline method `meth` of the unit, `Ok(None)` if it has none.
    fn inline_def(&mut self, lent: Lent<'_>, meth: SymbolId) -> Result<Option<TNodeId>, Refusal>;
    /// What macro call `call` expands to (dotty's `Splicer.splice`).
    fn expand_macro(&mut self, lent: Lent<'_>, call: &MacroCall) -> Result<Expanded, MacroError>;
    /// Lists the children of sealed class `s` without TASTy as a macro's `Symbol.children` sees
    /// them, after completing the classes beside it (dotty's `SymDenotation.children`).
    fn macro_children(&mut self, _lent: Lent<'_>, _s: SymbolId) -> Result<Vec<SymbolId>, Refusal> {
        Err(Refusal::gap("Symbol.children of a sealed class outside the typer"))
    }
    /// Completes `s`, a definition of the run a macro reads before it is typed (dotty's
    /// `SymDenotation.info`).
    fn complete_for_macro(&mut self, _lent: Lent<'_>, _s: SymbolId) {}
    /// Chooses the method overloaded call `call`, which a macro builds, is of, without implicit
    /// conversions, for the expansion at `in_call.0` in the context `in_call.1` of its inline call,
    /// if it is in one; `None` if none or several apply (dotty's `applyOverloaded`).
    fn overloaded(
        &mut self,
        _lent: Lent<'_>,
        _call: &OverloadedCall,
        _in_call: (Span, Option<Ctx>),
    ) -> Result<Option<SymbolId>, Refusal> {
        Err(Refusal::gap("Select.overloaded outside the typer"))
    }
    /// Determines the single abstract method type a function value of type `_function` gets as an
    /// argument of a parameter of type `_formal`; `None` where it keeps its type (dotty's `toSAM`).
    fn sam_for_macro(&mut self, _lent: Lent<'_>, _function: TypeId, _formal: TypeId) -> Option<TypeId> {
        None
    }
    /// The typed annotations on `s`, a symbol of the unit, in source order.
    fn annotations(&self, s: SymbolId) -> Vec<TNodeId>;
    /// Records `copy` as a fresh copy of symbol `s` and gives it the annotations of `s`.
    fn copied_symbol(&mut self, s: SymbolId, copy: SymbolId);
    /// Reports or refuses each of `classes`, defined by the expansion of the inline call at `at`,
    /// that dotty's `RefChecks` or `ElimErasedValueType` reject, as for a member overriding a final
    /// one (E164) or two members that clash after erasure (E120); at once if `checked`, for the
    /// code of `typeChecks`.
    fn check_expanded_classes(&mut self, _lent: Lent<'_>, _classes: &[SymbolId], _in: (Span, bool)) {}
    /// The definitions macro annotation call `call` returns (dotty's `MacroAnnotations.callMacro`).
    fn expand_annotation(&mut self, lent: Lent<'_>, call: &AnnotationCall) -> Result<Expanded, MacroError>;
    /// Exchanges the expansion around the implicit search that runs, whose inline candidates
    /// continue it; `None` for a search of the typer or in the code of `typeChecks`.
    fn swap_around_search(&mut self, around: Option<Box<AroundSearch>>) -> Option<Box<AroundSearch>> {
        around
    }
    /// The refusal the typer recorded so far, to restore after a speculative expansion.
    fn refusal_mark(&self) -> Option<RefusalMark> {
        None
    }
    /// Restores the refusal the typer recorded to `mark`.
    fn restore_refusals(&mut self, _mark: RefusalMark) {}
}

impl Inlining<'_> {
    /// Sets the context of outermost call `call` and the implicits around it: the call's own, or
    /// that of the typer's `Inlined` tree around it, also one whose call it has left, with the
    /// scopes of the implicits that tree defines.
    pub fn enter_outermost_call(&mut self, call: TNodeId) {
        self.outer_implicits.clear();
        self.outer_scopes.clear();
        if self.transparent_only {
            return;
        }
        self.ctx = self.host.call_ctx(call);
        let outermost = self.typer_calls.first().and_then(|&(_, c)| c).or(self.left_call);
        let Some((ctx, around)) = outermost.filter(|_| self.ctx.is_none()) else { return };
        self.ctx = Some(ctx);
        match super::implicit_scopes_at(self.tpd, self.u, (around, call)) {
            Some(scopes) => self.outer_scopes = scopes.into_iter().map(Scope::Implicits).collect(),
            None => {
                let mut implicits = Vec::new();
                self.implicit_defs(around, &mut implicits);
                self.outer_implicits = implicits;
            }
        }
    }

    /// An implicit argument of type `pt` at `at` in the context of the outermost call; `Ok(None)`
    /// if there is none. Refused where implicits the expansion defines may take part.
    pub fn summon(&mut self, pt: TypeId, at: Span) -> Result<Option<TNodeId>, Unsupported> {
        self.summon_ignoring(pt, at, (&[], &[]), true)
    }

    /// `summon` for a pattern of `summonFrom` or for `summonInline`, the type variables of the outer
    /// calls that the argument found constrains left open (dotty's `InlineReducer.reducePattern`
    /// and `Inlines.searchImplicitOrError`).
    pub fn summon_open(&mut self, pt: TypeId, at: Span) -> Result<Option<TNodeId>, Unsupported> {
        self.summon_ignoring(pt, at, (&[], &[]), false)
    }

    /// `summon` with the candidates `ignored` left out, in the nested scopes, outermost first, of
    /// the givens and implicits `defined` inside the expansion, its type variables instantiated if
    /// `force`.
    pub fn summon_ignoring(
        &mut self,
        pt: TypeId,
        at: Span,
        (ignored, defined): (&[SymbolId], &[Vec<SymbolId>]),
        force: bool,
    ) -> Result<Option<TNodeId>, Unsupported> {
        let ctx = self.search_ctx(pt, at, defined)?;
        let found = self.searched((pt, ignored), at, (ctx, force))?;
        let locals = self.outer_implicits.clone();
        match found {
            _ if locals.is_empty() => Ok(found),
            Some(f) if self.unshadowed_ref(f, &locals) => Ok(found),
            _ => Err((at, "implicit search in an inline body with local implicits").into()),
        }
    }

    /// Reports that `summon` of `pt` at `at` found nothing, for a call at `span`, and returns an
    /// error tree; refused with local implicits of the expansion or where the host reports nothing
    /// (`Host::missing_summoned`).
    pub fn missing_summoned(&mut self, pt: TypeId, at: Span, span: Span) -> Result<TNodeId, Unsupported> {
        let ctx = self.search_ctx(pt, at, &[])?;
        if !self.outer_implicits.is_empty() {
            return Err((span.focus(), NOT_FOUND).into());
        }
        let reported_at = if self.depth == 0 { span } else { self.outermost_span };
        let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
        if !self.host.missing_summoned(lent, pt, (reported_at, span), ctx) {
            return Err((span.focus(), NOT_FOUND).into());
        }
        self.count_speculative_error();
        self.note_error_source(span);
        Ok(self.error_tree(span))
    }

    /// Makes the context of a search of `pt` at `at` in the outermost call, owned by the definition
    /// around it, with the scopes of the expansion and the givens and implicits `defined` inside
    /// it; refused where implicits the expansion defines may take part.
    fn search_ctx(&mut self, pt: TypeId, at: Span, defined: &[Vec<SymbolId>]) -> Result<Ctx, Unsupported> {
        let Some(ctx) = self.ctx else {
            return Err((at, "implicit search without the call's context").into());
        };
        let outer = std::mem::take(&mut self.outer_implicits);
        let fits_outer = self.may_fit(&outer, pt);
        self.outer_implicits = outer;
        if self.local_implicits || fits_outer {
            return Err((at, "implicit search in an inline body with local implicits").into());
        }
        if !self.transparent_only {
            let lent = (&mut *self.u, &mut *self.tpd, &mut *self.names, &mut *self.fresh);
            if self.host.this_call_hides_implicits(lent, ctx).map_err(|what| (at, what))? {
                return Err(
                    (at, "implicit search of an inline call in this(...) of a class with implicits").into()
                );
            }
        }
        let mut ctx = self.phase_ctx(ctx);
        let definer = defined.iter().flatten().next_back().and_then(|&d| self.u.symbol(d).owner);
        let defined = defined.iter().filter(|d| !d.is_empty()).map(|d| Scope::Implicits(d.clone()));
        let scopes = self.outer_scopes.iter().chain(&self.scopes).cloned().collect::<Vec<_>>();
        for scope in scopes.into_iter().chain(defined) {
            ctx = self.within_scope(ctx, scope);
        }
        if let Some(owner) = definer.or(self.owner) {
            ctx = ctx.with_owner(owner);
        }
        Ok(ctx)
    }

    /// Gives `ctx` the phase of the code being expanded: a transparent call in an implicit argument
    /// found after the typer expands after it too.
    pub fn phase_ctx(&self, ctx: Ctx) -> Ctx {
        Ctx { after_typer: ctx.after_typer || self.after_typer, ..ctx }
    }

    /// Whether `t` is a reference whose name none of `locals` has, applied to such references
    /// as implicit arguments none of `locals` may be.
    fn unshadowed_ref(&mut self, t: TNodeId, locals: &[SymbolId]) -> bool {
        match *self.tpd.tree(t) {
            T::TypeApply { fun, .. } => self.unshadowed_ref(fun, locals),
            T::Apply { fun, args } => {
                let args = self.tpd.items(args).to_vec();
                self.unshadowed_ref(fun, locals)
                    && args.into_iter().all(|a| {
                        let tpe = self.tpd.tpe(a);
                        let tpe = self.u.widen(tpe);
                        !self.may_fit(locals, tpe) && self.unshadowed_ref(a, locals)
                    })
            }
            T::Ident { .. } | T::Select { .. } => self.tpd.sym(t).is_some_and(|s| {
                let name = &self.u.symbol(s).name;
                locals.iter().all(|&l| self.u.symbol(l).name != *name)
            }),
            _ => false,
        }
    }

    /// Reports error `msg` at `at`.
    pub fn error(&mut self, at: Span, msg: String) {
        self.count_speculative_error();
        self.host.error(at, msg);
    }

    /// Reports the errors and warnings `reports` of a macro; one at a position outside the
    /// outermost inline call, in inlined code, at that call (dotty's `SourcePosition.nonInlined`),
    /// silenced by a `@nowarn` around that position, or around a call around it in its file. One
    /// in the code of `typeChecks` stays where it is.
    pub fn report(&mut self, reports: Reports) {
        let call = self.outermost_span;
        for (level, at, msg) in reports {
            let inside = call.without_inlined_call().contains(at.without_inlined_call());
            let moved = at.is_in_other_source() || !inside;
            let inlined = self.depth > 0 && call.exists() && !call.is_in_other_source() && moved;
            let shown = if inlined { call } else { at };
            match level {
                Level::Error => {
                    self.count_speculative_error();
                    self.host.error(shown, msg);
                }
                Level::Warning | Level::Info => {
                    let in_file =
                        !at.is_in_other_source() && self.host.file_of(at) == self.host.file_of(call);
                    let calls = self.typer_calls.iter().map(|&(s, _)| s).chain(self.calls.iter().copied());
                    let stack: Vec<Span> = std::iter::once(at).chain(calls.filter(|_| in_file)).collect();
                    self.host.warning(shown, msg, call, inlined.then_some(&stack));
                }
            }
        }
    }

    /// Reports the warnings `warnings` of a macro that threw `StopMacroExpansion`, and an error at
    /// `at` if none has been reported.
    pub fn aborted(&mut self, warnings: Reports, at: Span) {
        self.count_speculative_error();
        self.report(warnings);
        if !self.host.has_errors() {
            self.error(at, ABORTED.to_owned());
        }
    }

    /// Whether one of the implicits `defs` of a typer's expansion around the call may be an
    /// argument of type `pt`: a method, or a value of a subtype of `pt`.
    fn may_fit(&mut self, defs: &[SymbolId], pt: TypeId) -> bool {
        defs.iter().any(|&d| {
            let info = self.u.info(d);
            self.u.symbol(d).kind != Kind::Val || self.u.is_subtype(info, pt)
        })
    }
}
