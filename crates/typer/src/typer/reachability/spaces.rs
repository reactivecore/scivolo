// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/patmat/Space.scala
//! The reachability of a case by the spaces of the exhaustivity check (dotty's
//! `checkReachability`).

use super::Verdict;
use super::literals::Literals;
use crate::tpd::TNodeId;
use crate::typer::Typer;
use crate::typer::exhaustivity::space::Space;
use crate::typer::exhaustivity::{Exhaustivity, Res, type_space};
use tasty::tags::NULLconst;
use tasty::{ANY, Type, TypeId};

/// The spaces of the earlier cases of one match (dotty's `prevs`) and of its selector.
pub struct Spaces {
    arithmetic: Exhaustivity,
    /// The values of the selector's type, `null` among them if it is nullable.
    target: Space,
    /// The space of `null`, if the selector's type is nullable without explicit nulls.
    null: Option<Space>,
    /// What each earlier case without a guard matches of the selector's values; a case the spaces
    /// do not model is left out.
    prevs: Vec<CoveredSpace>,
}

/// What an earlier case matches, with its literals.
struct CoveredSpace {
    space: Space,
    literals: Literals,
}

impl Spaces {
    /// Creates the spaces of a match on a selector of type `target`, `nullable` or not.
    pub fn new(t: &mut Typer<'_>, target: TypeId, nullable: bool) -> Self {
        let null = (nullable && !t.explicit_nulls).then(|| {
            let tpe = t.u.intern_type(Type::Constant(NULLconst, 0));
            Space::Typ(tpe, false)
        });
        let mut target = type_space(t, target);
        if let Some(null) = &null {
            target = Space::Or(vec![target, null.clone()]);
        }
        Spaces { arithmetic: Exhaustivity::for_reachability(), target, null, prevs: Vec::new() }
    }

    /// Decides whether case pattern `pat`, a `wildcard` or variable or not, matches values the
    /// earlier cases do not (dotty's `checkReachability` step): `Defer` if it and the earlier
    /// cases match nothing, `Unreachable` if the earlier cases match all it matches, `OnlyNull`
    /// for a wildcard on a nullable selector that only `null` reaches, unless `had_null_only`.
    /// Records what it matches unless it is `partial`. Refuses a pattern or a space the
    /// arithmetic does not model, which leaves the case to the type-based check.
    pub fn verdict(
        &mut self,
        t: &mut Typer<'_>,
        pat: TNodeId,
        wildcard: bool,
        partial: bool,
        had_null_only: bool,
    ) -> Res<Verdict> {
        let a = &mut self.arithmetic;
        let mut curr = if wildcard { Space::Typ(ANY, false) } else { a.project(t, pat)? };
        if let (true, Some(null)) = (wildcard, &self.null) {
            curr = Space::Or(vec![curr, null.clone()]);
        }
        let covered = a.intersect(t, &curr, &self.target)?;
        let covered = a.simplify(t, &covered)?;
        let covered = CoveredSpace { literals: Literals::of_space(t, &covered), space: covered };
        let verdict = self.decide(t, &covered, wildcard && !had_null_only);
        if !partial {
            self.prevs.push(covered);
        }
        verdict
    }

    /// Decides the verdict of a case that matches `covered`, a wildcard that may be reachable
    /// only by `null` if `may_be_null_only`, by the earlier cases that may match a value of it.
    fn decide(&mut self, t: &mut Typer<'_>, covered: &CoveredSpace, may_be_null_only: bool) -> Res<Verdict> {
        let overlapping = self.prevs.iter().filter(|p| p.literals.may_overlap(&covered.literals));
        let prevs = Space::Or(overlapping.map(|p| p.space.clone()).collect());
        let covered = &covered.space;
        let a = &mut self.arithmetic;
        let prev = a.simplify(t, &prevs)?;
        if prev == Space::Empty && *covered == Space::Empty {
            return Ok(Verdict::Defer);
        }
        if a.is_subspace(t, covered, &prev)? {
            return Ok(Verdict::Unreachable);
        }
        let Some(null) = self.null.clone().filter(|_| may_be_null_only) else {
            return Ok(Verdict::Reachable);
        };
        let only_null = a.is_subspace(t, covered, &Space::Or(vec![prev, null]))?;
        Ok(if only_null { Verdict::OnlyNull } else { Verdict::Reachable })
    }
}
