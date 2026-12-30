// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! Which implicits a search tries: those whose type may fit what is searched (dotty's
//! `filterMatching` with `candidateKind`).

mod classes;
mod conversions;
mod param_classes;
mod result_classes;
mod values;

pub use classes::cannot_fit;

use super::super::Typer;
use super::candidates::Candidate;
use super::views::Goal;
use crate::ctx::Ctx;
use tasty::{Type, TypeId};

/// What an implicit search looks for (dotty's expected type, a `ViewProto` for a view).
#[derive(Clone, Copy)]
pub enum Proto<'a> {
    /// A value of the type, as for a `using` parameter.
    Value(TypeId),
    /// A conversion of a tree of type `from` to fit `goal`, or a value with the extension method
    /// `goal` names for it, searched in `ctx`.
    View { from: TypeId, goal: Goal<'a>, ctx: Ctx },
}

/// What a candidate may serve for (dotty's `Candidate.Kind`).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Kind {
    /// Whether it may give the value searched, or convert the tree.
    pub fits: bool,
    /// Whether it may offer the extension method the goal names.
    pub extends: bool,
}

impl Kind {
    /// Tells whether the candidate may serve the search at all.
    pub fn is_eligible(self) -> bool {
        self.fits || self.extends
    }
}

/// The test of the candidates of one implicit search.
#[derive(Clone, Copy)]
pub struct Eligibility<'a> {
    proto: Proto<'a>,
}

impl<'a> Eligibility<'a> {
    pub fn new(proto: Proto<'a>) -> Self {
        Eligibility { proto }
    }

    /// Determines what candidate `c` may serve for by its type, the constraint unchanged (dotty's
    /// `candidateKind`):
    ///
    /// - the type parameters of `c` fit any type (dotty's `Mode.TypevarsMissContext`), the open type
    ///   variables of the types searched any within their bounds (dotty's `wildProto`);
    /// - implicit parameters of `c` are not searched;
    /// - what a method body or case around the search knows about types counts only where `c` is
    ///   defined inside it (`fits_by_unseen_relations`).
    pub fn candidate_kind(&self, t: &mut Typer<'_>, c: Candidate) -> Kind {
        t.complete(c.sym);
        Kind {
            fits: t.u.symbol(c.sym).is_implicit() && holds_where_defined(t, c, |t| self.fits(t, c)),
            extends: holds_where_defined(t, c, |t| self.extends(t, c)),
        }
    }

    /// Keeps the candidates of `group` that `candidate_kind` finds eligible.
    pub fn eligible(&self, t: &mut Typer<'_>, group: &[Candidate]) -> Vec<Candidate> {
        group.iter().copied().filter(|&c| self.candidate_kind(t, c).is_eligible()).collect()
    }

    fn fits(&self, t: &mut Typer<'_>, c: Candidate) -> bool {
        match self.proto {
            Proto::Value(pt) => values::gives_value(t, c, pt),
            Proto::View { from, goal, ctx } => conversions::converts(t, c, from, (goal, ctx)),
        }
    }

    fn extends(&self, t: &mut Typer<'_>, c: Candidate) -> bool {
        match self.proto {
            Proto::View { from, goal, .. } => {
                goal.member().is_some_and(|name| conversions::extends(t, c, from, name))
            }
            Proto::Value(_) => false,
        }
    }
}

/// Determines the type of candidate `c` as compared with the type searched (dotty's `normalize` of
/// its reference): the reference to a value, which fits its singleton type and by whose path its
/// members are named, or the declared type of a method, the class of a given kept.
pub fn reference_type(t: &mut Typer<'_>, c: Candidate) -> TypeId {
    let tpe = t.ref_type(c.prefix, c.sym);
    let info = t.method_info(tpe).unwrap_or(tpe);
    match *t.u.ty(info) {
        Type::Method { .. } | Type::Poly { .. } => info,
        Type::ByName(result) => result,
        _ => tpe,
    }
}

/// Tells whether `test` holds for candidate `c`, and holds too by only what the scope of `c` knows.
fn holds_where_defined(t: &mut Typer<'_>, c: Candidate, test: impl Fn(&mut Typer<'_>) -> bool) -> bool {
    test(t) && !t.fits_by_unseen_relations(c, test)
}
