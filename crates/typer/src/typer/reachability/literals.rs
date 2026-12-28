//! The literals a pattern matches, which tell apart cases that cannot cover each other.

use super::super::Typer;
use super::super::exhaustivity::space::Space;
use tasty::tags::{CLASSconst, NULLconst};
use tasty::{Type, TypeId};

/// The constant types of the values a pattern matches, as those of `1` and `X` in `case 1 | X` with
/// `final val X = 2`; empty for a pattern that matches others too, `null` or a `classOf`.
#[derive(Default)]
pub struct Literals(Vec<TypeId>);

impl Literals {
    /// Collects the literals of a pattern of type `tp`, a union by its operands.
    pub fn of_type(t: &mut Typer<'_>, tp: TypeId) -> Literals {
        let mut found = Vec::new();
        Literals(if collect(t, tp, &mut found) { found } else { Vec::new() })
    }

    /// Collects the literals of a pattern that matches the values of `space`.
    pub fn of_space(t: &mut Typer<'_>, space: &Space) -> Literals {
        let mut found = Vec::new();
        Literals(if collect_space(t, space, &mut found) { found } else { Vec::new() })
    }

    /// Whether the patterns of `self` and `other` may match a value in common.
    pub fn may_overlap(&self, other: &Literals) -> bool {
        self.0.is_empty() || other.0.is_empty() || self.0.iter().any(|c| other.0.contains(c))
    }
}

/// A type an earlier case covers, with its literals.
pub struct CoveredType {
    pub tpe: TypeId,
    pub literals: Literals,
}

impl CoveredType {
    /// Creates the covered type `tpe` with its literals.
    pub fn new(t: &mut Typer<'_>, tpe: TypeId) -> CoveredType {
        CoveredType { tpe, literals: Literals::of_type(t, tpe) }
    }
}

/// Adds the literals of `space` to `found`; `false` if it has other values.
fn collect_space(t: &mut Typer<'_>, space: &Space, found: &mut Vec<TypeId>) -> bool {
    match space {
        &Space::Typ(tp, _) => collect(t, tp, found),
        Space::Or(ss) => ss.iter().all(|s| collect_space(t, s, found)),
        Space::Empty | Space::Prod(_) => false,
    }
}

/// Adds the constant types that `tp` is, unites or refers to by stable values to `found`; `false`
/// if it has other values.
fn collect(t: &mut Typer<'_>, mut tp: TypeId, found: &mut Vec<TypeId>) -> bool {
    loop {
        match *t.u.ty(tp) {
            Type::Constant(NULLconst | CLASSconst, _) => return false,
            Type::Constant(..) | Type::Str(_) => {
                found.push(tp);
                return true;
            }
            Type::Or(a, b, _) => return collect(t, a, found) && collect(t, b, found),
            _ => {}
        }
        let Some(underlying) = t.is_term_ref(tp).then(|| t.u.widen_once(tp)).flatten() else {
            return false;
        };
        tp = underlying;
    }
}
