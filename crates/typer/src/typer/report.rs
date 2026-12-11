//! Constructs outside the subset and type errors, each with an error tree in its place.

use super::{Recorded, Refusal, RefusalKind, Typer, deferred_errors::NotedText, refusal_errors as refusal};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{NodeId, Span, TName};
use syntax::config::{Migration, Severity};
use syntax::diag::{Message, rewrite_notice};
use tasty::Type;

/// The refusal of a value that does not conform to the expected type and has no conversion to it.
pub const MISMATCH: Refusal = Refusal::failed_trial("adaptation").reported_as(refusal::TYPE_MISMATCH);
/// The refusal of a value that does not conform to the expected type where dotty may still
/// conform or convert it (`Typer::mismatch_uncertain`).
pub const UNCERTAIN_MISMATCH: Refusal = Refusal::gap("adaptation dotty may make");
/// The refusal of a call without an argument for a parameter that has no default.
pub const MISSING_ARGUMENT: Refusal =
    Refusal::failed_trial("missing argument").reported_as(refusal::MISSING_ARGUMENT);
/// The refusal of a call with more positional arguments than parameters.
pub const WRONG_ARITY: Refusal = Refusal::failed_trial("wrong arity");
/// The refusal of arguments applied to a value that neither is a method nor has an `apply`.
pub const NON_METHOD: Refusal =
    Refusal::failed_trial("application of a non-method").reported_as(refusal::NO_PARAMETERS);

/// The refusal recorded at a point and the first refusal of the code of `typeChecks` then.
#[derive(Clone, PartialEq)]
pub struct RefusalMark {
    pub recorded: Option<Recorded>,
    checked_first: Option<usize>,
}

impl RefusalMark {
    /// Tells whether `self` is `earlier` or differs only by a `FailedTrial` refusal.
    pub fn fails_only_since(&self, earlier: &RefusalMark) -> bool {
        let failure = self.recorded.as_ref().is_some_and(Recorded::is_failed_trial);
        self == earlier || failure && self.checked_first == earlier.checked_first
    }

    /// Tells whether `self` is `earlier` or differs only by a refusal of an error dotty reports
    /// there too (`FailedTrial` or `DottyError`).
    pub fn errs_only_since(&self, earlier: &RefusalMark) -> bool {
        let kind = self.recorded.as_ref().map(|r| r.kind);
        let error = matches!(kind, Some(RefusalKind::FailedTrial | RefusalKind::DottyError));
        self == earlier || error && self.checked_first == earlier.checked_first
    }
}

impl Typer<'_> {
    /// Records the refusal so far and the first refusal of the code of `typeChecks`.
    pub fn refusal_mark(&self) -> RefusalMark {
        RefusalMark {
            recorded: self.unsupported.clone(),
            checked_first: self.checked_code.and_then(|(_, f)| f),
        }
    }

    /// Restores the refusal recorded at `mark` and the first refusal of the code of `typeChecks`
    /// then.
    pub fn restore_refusals(&mut self, mark: RefusalMark) {
        self.unsupported = mark.recorded;
        if let Some((_, first)) = &mut self.checked_code {
            *first = mark.checked_first;
        }
    }

    /// Tells whether a refusal was recorded since `mark` other than a `FailedTrial` one: a
    /// call tried and refused so is refused, not failed, as dotty's trial of it may succeed.
    pub fn refused_since(&self, mark: &RefusalMark) -> bool {
        self.unsupported != mark.recorded && self.unsupported.as_ref().is_some_and(|r| !r.is_failed_trial())
    }

    /// Records that `id` is outside the subset; an error tree in its place.
    pub fn unsupported(&mut self, id: NodeId, what: impl Into<Refusal>) -> TNodeId {
        let span = self.ast.span(id);
        self.unsupported_at(span, what);
        self.error_tree(span)
    }

    /// Records that `id` is outside the subset if a lookup since `before`
    /// (`Universe::refused_lookups`) found a refused class or member (of a jar's Scala 2 class
    /// file, which dotty would read, or a Java source's class the reader refuses): an error tree in
    /// its place.
    pub fn lookup_refusal(&mut self, id: NodeId, before: usize) -> Option<TNodeId> {
        if self.u.refused_lookups() == before {
            return None;
        }
        let refusal = self.u.last_refused_lookup()?.to_owned();
        Some(self.unsupported_text(id, refusal))
    }

    /// Records that the construct at `span` is outside the subset; an error tree in its place.
    pub fn unsupported_tree(&mut self, span: Span, what: impl Into<Refusal>) -> TNodeId {
        self.unsupported_at(span, what);
        self.error_tree(span)
    }

    /// Records that `id` is outside the subset, a gap with text `text` made at run time; an error
    /// tree in its place.
    pub fn unsupported_text(&mut self, id: NodeId, text: String) -> TNodeId {
        let span = self.ast.span(id);
        self.unsupported_text_at(span, text);
        self.error_tree(span)
    }

    /// Records that the construct at `span` is outside the subset, a gap with text `text` made at
    /// run time.
    pub fn unsupported_text_at(&mut self, span: Span, text: String) {
        self.record_refusal(span, |_| Recorded::new(span, text));
    }

    /// Records as `unsupported_at` a refusal of a check dotty makes in `RefChecks`, after
    /// `PrepJSInterop`, as for `class B extends A` leaving an abstract member of `A` unimplemented;
    /// into `late.refusals` if they wait, outside `typeChecks` code.
    pub fn unsupported_after_prep(&mut self, span: Span, what: Refusal) {
        match &mut self.late.refusals {
            Some(late) if self.checked_code.is_none() => {
                late.push(NotedText { at: span, text: what.text.into() })
            }
            _ => self.unsupported_at(span, what),
        }
    }

    /// Records that the construct at `span` is outside the subset, an implicit attempt's refusal
    /// with the construct that attempt met.
    pub fn unsupported_at(&mut self, span: Span, what: impl Into<Refusal>) {
        let what = what.into();
        self.record_refusal(span, |undone| Recorded::with_undone(span, what, undone));
    }

    pub fn error(&mut self, id: NodeId, msg: impl Into<Message>) -> TNodeId {
        let span = self.ast.span(id);
        self.diags.error_at(span.start(), span.end(), span.point(), msg);
        self.error_tree(span)
    }

    /// Reports an error at `span`, with its point as the position; without a position if `span`
    /// does not exist or is in another source than the unit and the code of `typeChecks`.
    pub fn error_at(&mut self, span: Span, msg: impl Into<Message>) {
        match span.exists() && (!span.is_in_other_source() || self.checked_code.is_some()) {
            true => self.diags.error_at(span.start(), span.end(), span.point(), msg),
            false => self.diags.error_unpositioned(msg),
        }
    }

    /// Reports an error at `span` as `error_at` does, hiding later ones at `inner`, the position
    /// inside inlined code it stands for (dotty's `UniqueMessagePositions` of an inlined position).
    pub fn inlined_error_at(&mut self, span: Span, inner: Span, msg: impl Into<Message>) {
        let at = self.diags.items.len();
        self.error_at(span, msg);
        if let Some(d) = self.diags.items.get_mut(at).filter(|d| d.offset.is_some() && inner.exists()) {
            d.logged = (inner.start(), inner.end());
        }
    }

    pub fn warning_at(&mut self, span: Span, msg: impl Into<Message>) {
        match span.exists() && !span.is_in_other_source() {
            true => self.diags.warning_at(span.start(), span.end(), span.point(), msg),
            false => self.diags.warning_unpositioned(msg),
        }
    }

    /// Reports `msg` at `span` as an error, a warning or not at all, as the source version
    /// reports legacy construct `m` (dotty's `report.errorOrMigrationWarning`).
    pub fn error_or_migration_warning(&mut self, span: Span, msg: impl Into<Message>, m: Migration) {
        match m.severity(self.source_version) {
            Some(Severity::Error) => self.error_at(span, msg),
            Some(Severity::Warning) => self.warning_at(span, msg),
            None => {}
        }
    }

    /// `diag::rewrite_notice` of `what` under `-source version`, empty in the REPL.
    pub fn rewrite_notice(&self, what: &str, version: &str) -> String {
        if self.interactive { String::new() } else { rewrite_notice(what, version, "") }
    }

    pub fn error_tree(&mut self, span: Span) -> TNodeId {
        let name = TName { name: self.name(names::nme::ERROR), is_type: false };
        let tpe = self.u.intern_type(Type::Error);
        self.tpd.node(T::Ident { name }, span, Some(tpe), None)
    }

    /// Whether the type of tree `t`, widened, is the error type.
    pub fn is_error(&mut self, t: TNodeId) -> bool {
        let tpe = self.u.widen(self.tpd.tpe(t));
        *self.u.ty(tpe) == Type::Error
    }

    /// Determines whether a member of tree `t` has the error type: the type of `t`, widened, is
    /// the error type or refers to a type with that info, as an alias found cyclic (dotty's
    /// `findMember` on an `ErrorType`).
    pub fn selects_from_error(&mut self, t: TNodeId) -> bool {
        if self.is_error(t) {
            return true;
        }
        let tpe = self.u.widen(self.tpd.tpe(t));
        let Some(s) = self.u.sym_of(tpe) else { return false };
        let info = self.u.info(s);
        self.u.is_type_symbol(s) && *self.u.ty(info) == Type::Error
    }
}
