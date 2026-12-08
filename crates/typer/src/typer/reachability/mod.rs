// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The unreachable-case warnings of typed patterns (dotty's `SpaceEngine.checkReachability`) on
//! spaces that are unions of types.

mod projection;

use super::Typer;
use crate::defn::BOXED;
use crate::tpd::{TNodeId, Tree as T};
use projection::Projected;
use syntax::ast::tree::MatchKind;
use syntax::diag::{Diagnostic, Diagnostics, ErrorMessageId, Level, Message, MessageId, Phase};
use tasty::{Type, TypeId};

/// The primitive value classes whose values may equal one of another such class.
const NUMERIC: [&str; 7] =
    ["scala.Byte", "scala.Short", "scala.Char", "scala.Int", "scala.Long", "scala.Float", "scala.Double"];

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
struct Prev {
    /// The values of the selector's type each typed or wildcard case covers.
    types: Vec<TypeId>,
    /// A wildcard or `null` case covers `null`.
    null: bool,
    /// The unreachable-but-for-null warning was reported (dotty's `hadNullOnly`).
    had_null_only: bool,
}

impl Typer<'_> {
    /// Warns that a case of a match on `sel` of type `sel_tpe` is unreachable if its typed pattern
    /// `case x: T`, its stable identifier pattern or its alternatives of those match no value of
    /// the selector's type or only values that earlier cases without guards match (dotty's
    /// `checkReachability`), as `case c: Cell[Int]` after `case c: Cell[Any]`, `case E.B` or
    /// `case E.B | E.C` on `E.A`, or a second `case K.x`, and drops the
    /// unchecked warnings at its pattern. A selector naming an object or enum case keeps its
    /// singleton type, nullable as its class is. A case matching no
    /// value is reported once a later case is reachable. Other patterns are not checked and
    /// count as matching nothing, but a wildcard or variable as matching all; matches on an
    /// `@unchecked` selector and inline matches are not checked.
    pub fn check_reachability(&mut self, sel: TNodeId, sel_tpe: TypeId, cases: &[TNodeId], kind: MatchKind) {
        if kind == MatchKind::Inline || self.is_unchecked_selector(sel) {
            return;
        }
        let sel_ref = self.tpd.tpe(sel);
        let widened = self.u.widen(sel_tpe);
        let underlying = if self.is_unique_value_ref(sel_ref) { sel_ref } else { widened };
        let target = self.dealiased(underlying);
        let widened = self.dealiased(widened);
        let nullable = self.is_nullable_selector(widened);
        let mut prev = Prev { types: Vec::new(), null: false, had_null_only: false };
        let mut deferred: Vec<TNodeId> = Vec::new();
        for &c in cases {
            let T::CaseDef { pat, guard, .. } = *self.tpd.tree(c) else { continue };
            let curr = match self.case_projection(pat) {
                Projected::Typed(t) => t,
                Projected::Wildcard => {
                    deferred.drain(..).for_each(|d| self.warn_unreachable(d, unreachable_case()));
                    self.check_wildcard_case(pat, target, nullable, &mut prev);
                    if guard.is_none() {
                        prev.types.push(target);
                        prev.null = true;
                    }
                    continue;
                }
                Projected::Null => {
                    prev.null |= guard.is_none();
                    continue;
                }
                Projected::Other => continue,
            };

            let covered = self.covered(curr, target);
            if prev.types.is_empty() && covered.is_none() {
                deferred.push(pat);
                continue;
            }
            deferred.drain(..).for_each(|d| self.warn_unreachable(d, unreachable_case()));
            if covered.is_none_or(|k| self.is_covered_by(k, &prev.types)) {
                self.warn_unreachable(pat, unreachable_case());
            }
            if let (None, Some(k)) = (guard, covered) {
                prev.types.push(k);
            }
        }
    }

    /// Warns that wildcard or variable pattern `pat` on a selector of type `target`, `nullable`
    /// or not, is unreachable if earlier cases `prev` cover all values, or, the first time, that
    /// it is unreachable but for `null` if they cover all but `null`.
    fn check_wildcard_case(&mut self, pat: TNodeId, target: TypeId, nullable: bool, prev: &mut Prev) {
        if !self.is_covered_by(target, &prev.types) {
            return;
        }
        let typed_null = self.explicit_nulls && prev.types.iter().any(|&p| self.has_null_explicitly(p));
        if prev.null || typed_null || !nullable {
            self.warn_unreachable(pat, unreachable_case());
        } else if !prev.had_null_only {
            prev.had_null_only = true;
            self.warn_unreachable(pat, only_null_case());
        }
    }

    /// The values of type `curr` that the selector's type `target` has (dotty's `intersect` of two
    /// types), a union `curr` or `target` by each operand; none if the two are disjoint.
    fn covered(&mut self, curr: TypeId, target: TypeId) -> Option<TypeId> {
        let parts = match (*self.u.ty(curr), *self.u.ty(target)) {
            (Type::Or(a, b, soft), _) => Some(((a, target), (b, target), soft)),
            (_, Type::Or(a, b, soft)) => Some(((curr, a), (curr, b), soft)),
            _ => None,
        };
        if let Some(((a, ta), (b, tb), soft)) = parts {
            return match (self.covered(a, ta), self.covered(b, tb)) {
                (Some(a), Some(b)) => Some(self.u.intern_type(Type::Or(a, b, soft))),
                (a, b) => a.or(b),
            };
        }
        if self.u.is_subtype(curr, target) {
            return Some(curr);
        }
        if self.u.is_subtype(target, curr) {
            return Some(target);
        }
        if !self.may_equal_primitive(curr, target) && self.u.provably_disjoint(curr, target) {
            return None;
        }
        Some(self.u.intern_type(Type::And(curr, target)))
    }

    /// Whether values of `a` and `b` may be equal though their types are disjoint: both of
    /// numeric value classes, or one of a primitive value class and the other of its box; a
    /// singleton by its underlying type.
    fn may_equal_primitive(&mut self, a: TypeId, b: TypeId) -> bool {
        let (a, b) = (self.u.widen(a), self.u.widen(b));
        let (Some(ca), Some(cb)) = (self.u.class_symbol(a), self.u.class_symbol(b)) else { return false };
        let (na, nb) = (self.u.full_name(ca), self.u.full_name(cb));
        let numeric = |n: &str| NUMERIC.contains(&n);
        let boxes = |p: &str, q: &str| BOXED.iter().any(|&(x, y)| x == p && y == q);
        numeric(&na) && numeric(&nb) || boxes(&na, &nb) || boxes(&nb, &na)
    }

    /// Whether type `k` is covered by one of `prevs`, a union by covering each operand.
    fn is_covered_by(&mut self, k: TypeId, prevs: &[TypeId]) -> bool {
        if prevs.iter().any(|&p| self.u.is_subtype(k, p)) {
            return true;
        }
        let dealiased = self.dealiased(k);
        match *self.u.ty(dealiased) {
            Type::Or(a, b, _) => self.is_covered_by(a, prevs) && self.is_covered_by(b, prevs),
            _ => false,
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
        let point = if matches!(self.tpd.tree(pat), T::Select { .. }) { span.point() } else { start };
        let mut warning = Diagnostics::default();
        warning.warning_at(start, end, point, message);
        warning.items.iter_mut().for_each(|d| d.phase = Phase::PatternMatcher);
        self.late.erasure.items.splice(at..at, warning.items);
    }
}
