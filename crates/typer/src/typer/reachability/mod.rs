// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The unreachable-case warnings of typed patterns (dotty's `SpaceEngine.checkReachability`) on
//! spaces that are unions of types.

mod products;
mod projection;

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use projection::{Prod, Projected};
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
    types: Vec<TypeId>,
    /// The extractor patterns of the cases, as far as they match the selector's type.
    prods: Vec<Prod>,
    /// A wildcard or `null` case covers `null`.
    null: bool,
    /// The unreachable-but-for-null warning was reported (dotty's `hadNullOnly`).
    had_null_only: bool,
}

impl Typer<'_> {
    /// Warns that a case of a match on `sel` of type `sel_tpe` is unreachable if its typed pattern
    /// `case x: T`, its literal, its stable identifier pattern or its alternatives of those match
    /// no value of the selector's type or only values that earlier cases without guards or
    /// sub-cases match (dotty's `checkReachability`), as `case c: Cell[Int]` after
    /// `case c: Cell[Any]`, `case E.B` or `case E.B | E.C` on `E.A`, a second `case K.x` or
    /// `case 1`, or `case _` after `case true` and `case false`, and drops the unchecked warnings
    /// at its pattern. An extractor pattern is unreachable if an earlier typed case of its type
    /// or one earlier extractor pattern of the same `unapply` covers it, as a second
    /// `case Some(_: List[Int])`; one whose type is disjoint from the selector's is not checked.
    /// A selector naming an object or enum case keeps its singleton type, nullable as its class
    /// is. A case matching no value is reported once a later case is reachable. Other patterns,
    /// `unapplySeq` ones included, are not checked and count as matching nothing, but a wildcard
    /// or variable as matching all; matches on an `@unchecked` selector and inline matches are not
    /// checked.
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
        let mut prev = Prev { types: Vec::new(), prods: Vec::new(), null: false, had_null_only: false };
        let mut deferred: Vec<TNodeId> = Vec::new();
        for &c in cases {
            let T::CaseDef { pat, guard, body } = *self.tpd.tree(c) else { continue };
            let partial =
                guard.is_some() || matches!(self.tpd.tree(body), T::Match { kind: MatchKind::Sub, .. });
            let covered = match self.case_projection(pat) {
                Projected::Typed(t) => self.covered(t, target).map(Projected::Typed),
                Projected::Prod(p) => match self.covered_product(p, target) {
                    Some(p) => Some(Projected::Prod(p)),
                    None => continue,
                },
                Projected::Wildcard => {
                    deferred.drain(..).for_each(|d| self.warn_unreachable(d, unreachable_case()));
                    self.check_wildcard_case(pat, target, nullable, &mut prev);
                    if !partial {
                        prev.types.push(target);
                        prev.null = true;
                    }
                    continue;
                }
                Projected::Null => {
                    prev.null |= !partial;
                    continue;
                }
                Projected::Other => continue,
            };

            if prev.types.is_empty() && prev.prods.is_empty() && covered.is_none() {
                deferred.push(pat);
                continue;
            }
            deferred.drain(..).for_each(|d| self.warn_unreachable(d, unreachable_case()));
            if covered.as_ref().is_none_or(|k| self.is_space_covered(k, &prev)) {
                self.warn_unreachable(pat, unreachable_case());
            }
            match covered {
                Some(Projected::Typed(k)) if !partial => prev.types.push(k),
                Some(Projected::Prod(p)) if !partial => prev.prods.push(p),
                _ => {}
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
        let u = &*self.u;
        let boxes = |p, q| u.boxed_class_name(p).is_some_and(|n| u.has_full_name(q, &n));
        u.is_numeric_value_class(ca) && u.is_numeric_value_class(cb) || boxes(ca, cb) || boxes(cb, ca)
    }

    /// Whether type `k` is covered by one of `prevs`, a union by covering each operand.
    fn is_covered_by(&mut self, k: TypeId, prevs: &[TypeId]) -> bool {
        if prevs.iter().any(|&p| self.u.is_subtype(k, p)) {
            return true;
        }
        let dealiased = self.dealiased(k);
        match *self.u.ty(dealiased) {
            Type::Or(a, b, _) => self.is_covered_by(a, prevs) && self.is_covered_by(b, prevs),
            _ => self.is_boolean_covered(dealiased, prevs),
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
