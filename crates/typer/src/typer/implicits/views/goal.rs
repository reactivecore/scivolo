//! What the result of a conversion must offer: a type to conform to or a member to have.

use super::super::super::{Pt, Typer};
use super::open_views::ViewProto;
use syntax::ast::NodeId;
use syntax::names::Name;
use tasty::TypeId;

/// What a conversion's result must offer.
#[derive(Clone, Copy)]
pub enum Goal<'a> {
    /// A type to conform to, as `BigInt` for `val n: BigInt = 1`.
    Conform(TypeId),
    /// A member to have, as `twice` for `"ab".twice`.
    Member(&'a str),
    /// A member applied to type arguments, as `asExprOf[Int]`.
    TypeApplied(&'a str),
    /// A member of which another member is selected, expected as given: `asJava` of
    /// `xs.asJava.get(0)` with `get`.
    Selected(&'a str, (Name, Pt)),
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
            Pt::PolyFun(_) => Goal::TypeApplied(name),
            _ => Goal::Member(name),
        }
    }

    /// The member the converted tree must have.
    pub fn member(self) -> Option<&'a str> {
        match self {
            Goal::Member(name)
            | Goal::TypeApplied(name)
            | Goal::Selected(name, _)
            | Goal::Call(name, _)
            | Goal::Typed(name, _)
            | Goal::Applied(name, _) => Some(name),
            Goal::Conform(_) => None,
        }
    }
}

impl Typer<'_> {
    /// Gives the goal of a conversion of the qualifier of selection `id` of `name` with expected
    /// type `pt`, with the member selected of `id` if it is a qualifier itself.
    pub fn selection_goal<'a>(&self, id: NodeId, name: &'a str, pt: Pt) -> Goal<'a> {
        match (pt, self.selected_members.get(&id)) {
            (Pt::Any, Some(s)) => Goal::Selected(name, s.member),
            _ => Goal::of_select(name, pt),
        }
    }
}
