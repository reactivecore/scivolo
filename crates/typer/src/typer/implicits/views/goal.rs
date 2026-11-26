//! What the result of a conversion must offer: a type to conform to or a member to have.

use super::super::super::Pt;
use super::open_views::ViewProto;
use tasty::TypeId;

/// What a conversion's result must offer.
#[derive(Clone, Copy)]
pub enum Goal<'a> {
    /// A type to conform to, as `BigInt` for `val n: BigInt = 1`.
    Conform(TypeId),
    /// A member to have, as `twice` for `"ab".twice`.
    Member(&'a str),
    /// A member applied to the arguments of a `FunProto`, by its index in `Typer::protos`.
    Call(&'a str, usize),
    /// A member whose value is expected to conform to a type.
    Typed(&'a str, TypeId),
    /// A member applied to arguments the divergence check counts, by their prototype.
    Applied(&'a str, &'a ViewProto),
}

impl<'a> Goal<'a> {
    /// Gives the goal of a conversion of the qualifier of a selection of `name` with expected
    /// type `pt`.
    pub fn of_select(name: &'a str, pt: Pt) -> Goal<'a> {
        match pt {
            Pt::Fun(proto) => Goal::Call(name, proto),
            Pt::Type(t) => Goal::Typed(name, t),
            _ => Goal::Member(name),
        }
    }

    /// The member the converted tree must have.
    pub fn member(self) -> Option<&'a str> {
        match self {
            Goal::Member(name) | Goal::Call(name, _) | Goal::Typed(name, _) | Goal::Applied(name, _) => {
                Some(name)
            }
            Goal::Conform(_) => None,
        }
    }
}
