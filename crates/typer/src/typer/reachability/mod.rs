// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The unreachable-case warnings of patterns (dotty's `SpaceEngine.checkReachability`).

mod by_types;
mod fitting;
mod literals;
mod products;
pub(super) mod projection;
mod spaces;

use super::Typer;
use super::exhaustivity::checkable::selector_type;
use crate::tpd::{TNodeId, Tree as T};
use literals::CoveredType;
use projection::{Prod, Projected};
use spaces::Spaces;
use syntax::ast::tree::MatchKind;
use syntax::diag::{Diagnostic, Diagnostics, ErrorMessageId, Level, Message, MessageId, Phase};
use tasty::{Type, TypeId};

/// Builds dotty's `MatchCaseUnreachable` message.
pub fn unreachable_case() -> Message {
    let id = MessageId {
        code: ErrorMessageId::MatchCaseUnreachable,
        kind: "Match case Unreachable",
        explained: true,
    };
    Message { text: "Unreachable case".into(), id: Some(id) }
}

/// Builds dotty's `MatchCaseOnlyNullWarning` message.
fn only_null_case() -> Message {
    let id =
        MessageId { code: ErrorMessageId::MatchCaseOnlyNullWarning, kind: "Pattern Match", explained: false };
    let text =
        "Unreachable case except for null (if this is intentional, consider writing case null => instead).";
    Message { text: text.into(), id: Some(id) }
}

/// What the earlier cases without guards cover (dotty's `prevs`).
pub struct Prev {
    /// The values of the selector's type each typed, literal or wildcard case covers.
    types: Vec<CoveredType>,
    /// The extractor patterns of the cases, as far as they match the selector's type.
    prods: Vec<Prod>,
    /// A wildcard or `null` case covers `null`.
    null: bool,
    /// The unreachable-but-for-null warning was reported (dotty's `hadNullOnly`).
    had_null_only: bool,
}

/// What a case's pattern matches beside the earlier cases, from the weakest verdict.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verdict {
    /// The check does not model the pattern.
    Unknown,
    Reachable,
    /// The case and the earlier ones match nothing; it is reported once a later case is reachable.
    Defer,
    /// A wildcard reachable only by `null`.
    OnlyNull,
    Unreachable,
}

impl Typer<'_> {
    /// Warns that a case of a match on `sel` of type `sel_tpe` is unreachable (E030) if it matches
    /// no value of the selector's type or only values that earlier cases without guards or
    /// sub-cases match, or, once, that a wildcard is unreachable but for `null` (E121) (dotty's
    /// `checkReachability`), and drops the unchecked warnings at its pattern. Two checks decide,
    /// the stronger verdict wins: the spaces of the exhaustivity check (`Spaces`), as
    /// `case Some(_)` after `case Some(true)` and `case Some(false)`, and a check on types, as
    /// `case c: Cell[Int]` after `case c: Cell[Any]`, `case E.B` on `E.A`, a second `case K.x`,
    /// or a second `case Some(_: List[Int])` of a custom `unapply`. A pattern neither models, an
    /// `unapplySeq` one among them, is not checked and counts as matching nothing, but a
    /// wildcard or variable as matching all. A selector naming an object or enum case or of a
    /// constant type keeps its singleton type, nullable as its class is; one of `x.type & Int` is
    /// checked as `Int`. A case matching no value
    /// is reported once a later case is reachable, one only the spaces found once they decide a
    /// later case; a later one they refuse whose type does not fit the selector's (`may_fit`)
    /// counts for neither.
    /// Matches on an `@unchecked` selector and inline matches are not checked.
    pub fn check_reachability(&mut self, sel: TNodeId, sel_tpe: TypeId, cases: &[TNodeId], kind: MatchKind) {
        if kind == MatchKind::Inline || self.is_unchecked_selector(sel) {
            return;
        }
        let mut target = selector_type(self, sel);
        while let Type::And(a, b) = *self.u.ty(target)
            && let Some(other) = [(a, b), (b, a)].into_iter().find(|&(s, _)| self.u.is_singleton(s))
        {
            target = self.dealiased(other.1);
        }
        let widened = self.u.widen(sel_tpe);
        let widened = self.dealiased(widened);
        let nullable = self.is_nullable_selector(widened);
        let mut prev = Prev { types: Vec::new(), prods: Vec::new(), null: false, had_null_only: false };
        let mut spaces = Spaces::new(self, target, nullable);
        let mut deferred: Vec<(TNodeId, Verdict)> = Vec::new();
        for &c in cases {
            let T::CaseDef { pat, guard, body } = *self.tpd.tree(c) else { continue };
            let partial =
                guard.is_some() || matches!(self.tpd.tree(body), T::Match { kind: MatchKind::Sub, .. });
            let projected = self.case_projection(pat);
            let wildcard = matches!(projected, Projected::Wildcard);
            let had_null_only = prev.had_null_only;
            let by_spaces = spaces.verdict(self, pat, wildcard, partial, had_null_only);
            let decided = by_spaces.is_ok() || self.may_fit(&projected, target);
            let by_types = self.type_verdict(projected, target, nullable, partial, &mut prev);
            let refused = by_spaces.is_err();
            match by_types.max(by_spaces.unwrap_or(Verdict::Unknown)) {
                Verdict::Unknown => {}
                Verdict::Defer => deferred.push((pat, by_types)),
                verdict if !decided && verdict != Verdict::Unreachable => {}
                verdict => {
                    let reported = deferred.extract_if(.., |d| !refused || d.1 == Verdict::Defer);
                    reported.for_each(|(d, _)| self.warn_unreachable(d, unreachable_case()));
                    if verdict == Verdict::Unreachable {
                        self.warn_unreachable(pat, unreachable_case());
                    } else if verdict == Verdict::OnlyNull {
                        prev.had_null_only = true;
                        self.warn_unreachable(pat, only_null_case());
                    }
                }
            }
        }
    }

    /// Warns with `message` that the case of pattern `pat` is unreachable, before the diagnostics
    /// of erasure in its range as dotty's pattern matcher runs before erasure, and drops the
    /// warnings of erasure there, which dotty's reporter hides (`UniqueMessagePositions`); a
    /// selection's at its name.
    fn warn_unreachable(&mut self, pat: TNodeId, message: Message) {
        let span = self.tpd.span(pat);
        let (start, end) = (span.start(), span.end());
        let within = |d: &Diagnostic| d.logged.0 <= end && start <= d.logged.1;
        self.late.erasure.items.retain(|d| d.level != Level::Warning || !within(d));
        let items = &self.late.erasure.items;
        let at = items.iter().position(within).unwrap_or(items.len());
        let at_point = matches!(self.tpd.tree(pat), T::Select { .. } | T::UnApply { .. });
        let point = if at_point { span.point() } else { start };
        let mut warning = Diagnostics::default();
        warning.warning_at(start, end, point, message);
        warning.items.iter_mut().for_each(|d| d.phase = Phase::PatternMatcher);
        self.late.erasure.items.splice(at..at, warning.items);
    }
}
