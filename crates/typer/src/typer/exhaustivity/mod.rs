// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! The warning that a match may not be exhaustive (dotty's `SpaceEngine.checkExhaustivity`).

pub(super) mod checkable;
mod children;
mod decompose;
mod display;
mod erase;
pub(super) mod fields;
mod intersect;
mod minus;
pub(super) mod project;
pub(super) mod space;
pub(super) mod unnamed_children;

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::FxHashMap;
use space::Space;
use syntax::ast::Attrs;
use syntax::ast::tree::MatchKind;
use syntax::diag::{Diagnostics, ErrorMessageId, Message, MessageId, Phase};
use tasty::{SymbolId, Type, TypeId};

/// The most steps of space arithmetic one match gets; a match that needs more is not checked.
const MAX_SPACE_STEPS: usize = 20_000;
/// The most counterexamples a warning shows (dotty's `PatternMatchExhaustivity`).
const MAX_SHOWN: usize = 6;
/// The most counterexamples dotty's `dedup` looks through.
const MAX_DEDUP: usize = 10;

/// A space the check does not support, which leaves the match unchecked.
pub struct Unsupported;

/// The result of a step of the check.
pub type Res<T> = Result<T, Unsupported>;

/// The exhaustivity check of one match, with its budget of steps, the parts of the types it
/// decomposed and the case classes it expanded.
#[derive(Default)]
pub struct Exhaustivity {
    steps: usize,
    decomposed: FxHashMap<TypeId, Option<Vec<TypeId>>>,
    /// Whether a case class type has a field without values.
    empty_fields: FxHashMap<TypeId, bool>,
    /// The case classes whose fields are being simplified.
    expanding: Vec<SymbolId>,
    /// Whether the spaces are those of the reachability check (dotty's without
    /// `ExpandingCaseClassesKey`): extractor patterns keep their `unapply` reference and type
    /// arguments, wildcards have their type, `null` its constant type, and case classes with a
    /// field without values are not empty.
    reachability: bool,
}

impl Exhaustivity {
    /// Creates the space arithmetic of the reachability check of one match.
    pub fn for_reachability() -> Self {
        Exhaustivity { reachability: true, ..Exhaustivity::default() }
    }

    /// Warns (E029) that match `sel match { cases }` of `kind` may not be exhaustive, with up to
    /// six patterns of the values no case without a guard matches (dotty's `checkExhaustivity`),
    /// as `It would fail on pattern case: B, C(_)` for a sealed trait with children `A`, `B` and
    /// `C` and only `case A() =>`. Checks matches on sealed types, enums, unions, `Boolean` and
    /// case classes and tuples of them (dotty's `exhaustivityCheckable`). Leaves unchecked
    /// inline and sub-matches, the matches of pattern definitions, generators and partial
    /// functions (by the `attrs` of the selector), `@unchecked` and `runtimeChecked` selectors,
    /// selectors whose type arguments are type parameters of a non-covariant parameter (GADTs),
    /// and matches with a pattern or a type the check does not model (ADR 0181).
    pub fn check(t: &mut Typer<'_>, (sel, attrs): (TNodeId, Attrs), cases: &[TNodeId], kind: MatchKind) {
        let unchecked = [Attrs::CHECK_PAT_DEF, Attrs::CHECK_GEN_FROM, Attrs::PARTIAL_CASES];
        if kind != MatchKind::Plain || unchecked.into_iter().any(|a| attrs.contains(a)) {
            return;
        }
        if !checkable::is_checked_selector(t, sel) {
            return;
        }
        let uncovered = t.completing_types(|t| Exhaustivity::default().uncovered(t, sel, cases));
        let Ok(uncovered) = uncovered else { return };
        if uncovered.is_empty() {
            return;
        }
        let shown: Vec<String> =
            uncovered.iter().take(MAX_SHOWN).map(|s| display::display(t, s, false)).collect();
        warn(t, sel, not_exhaustive(&shown.join(", "), uncovered.len() > MAX_SHOWN));
    }

    /// The values of the selector that no case without a guard matches, as spaces without unions.
    fn uncovered(&mut self, t: &mut Typer<'_>, sel: TNodeId, cases: &[TNodeId]) -> Res<Vec<Space>> {
        let target = checkable::selector_type(t, sel);
        if checkable::has_gadt_type_param(t, target, true) {
            return Err(Unsupported);
        }
        let mut patterns = Vec::new();
        for &c in cases {
            let T::CaseDef { pat, guard, body } = *t.tpd.tree(c) else { return Err(Unsupported) };
            let sub = matches!(t.tpd.tree(body), T::Match { kind: MatchKind::Sub, .. });
            if guard.is_none() && !sub {
                patterns.push(self.project(t, pat)?);
            }
        }
        patterns.reverse();
        let target = type_space(t, target);
        let rest = self.minus(t, &target, &Space::Or(patterns))?;
        let rest = self.simplify(t, &rest)?;
        let uncovered: Vec<Space> = self.flatten(&rest)?.into_iter().filter(|s| *s != Space::Empty).collect();
        self.dedup(t, uncovered)
    }

    /// Drops the first of `spaces` the others cover, if there are fewer than ten (dotty's `dedup`).
    fn dedup(&mut self, t: &mut Typer<'_>, mut spaces: Vec<Space>) -> Res<Vec<Space>> {
        if spaces.len() <= 1 || spaces.len() >= MAX_DEDUP {
            return Ok(spaces);
        }
        for i in 0..spaces.len() {
            let others: Vec<Space> =
                spaces.iter().enumerate().filter(|&(j, _)| j != i).map(|(_, s)| s.clone()).collect();
            if self.is_subspace(t, &spaces[i], &Space::Or(others))? {
                spaces.remove(i);
                return Ok(spaces);
            }
        }
        Ok(spaces)
    }

    /// Counts a step; refuses once the budget is spent.
    fn step(&mut self) -> Res<()> {
        self.steps += 1;
        if self.steps > MAX_SPACE_STEPS { Err(Unsupported) } else { Ok(()) }
    }
}

/// Gives the space of the values of type `tp`, a union by its operands (dotty's `project` of a
/// type).
pub fn type_space(t: &mut Typer<'_>, tp: TypeId) -> Space {
    match *t.u.ty(tp) {
        Type::Or(a, b, _) => Space::Or(vec![type_space(t, a), type_space(t, b)]),
        _ => Space::Typ(tp, true),
    }
}

/// Builds dotty's `PatternMatchExhaustivity` message of counterexamples `shown`, `more` if some
/// were left out.
fn not_exhaustive(shown: &str, more: bool) -> Message {
    let id = MessageId {
        code: ErrorMessageId::PatternMatchExhaustivity,
        kind: "Pattern Match Exhaustivity",
        explained: true,
    };
    let addendum = if more { "\n(More unmatched cases are elided)" } else { "" };
    let text = format!("match may not be exhaustive.\n\nIt would fail on pattern case: {shown}{addendum}");
    Message { text, id: Some(id) }
}

impl Typer<'_> {
    /// Drops the diagnostics of erasure from `mark` on, those of an inline method's body, but the
    /// warnings of the pattern matcher (E029, E030, E121), which dotty also reports at the
    /// definition.
    pub fn drop_late_diagnostics_of_inline_body(&mut self, mark: usize) {
        let kept: Vec<_> =
            self.late.erasure.items.drain(mark..).filter(|d| d.phase == Phase::PatternMatcher).collect();
        self.late.erasure.items.extend(kept);
    }
}

/// Warns with `message` at selector `sel`, before the diagnostics of erasure from there on, as
/// dotty's pattern matcher runs before erasure.
fn warn(t: &mut Typer<'_>, sel: TNodeId, message: Message) {
    let span = t.tpd.span(sel);
    let items = &t.late.erasure.items;
    let at = items.iter().position(|d| d.logged.0 >= span.start()).unwrap_or(items.len());
    let mut warning = Diagnostics::default();
    warning.warning_at(span.start(), span.end(), span.point(), message);
    warning.items.iter_mut().for_each(|d| d.phase = Phase::PatternMatcher);
    t.late.erasure.items.splice(at..at, warning.items);
}
