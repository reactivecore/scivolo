//! The failures that only mean an implicit candidate does not fit; the search goes on with the
//! next candidate.

use super::super::refusal::Refusal;
use super::super::refusal_errors::{MISSING_GIVEN, OUTSIDE_BOUND};

/// The failure of a candidate whose type does not fit.
pub const OTHER_TYPE: Refusal = Refusal::misfit("implicit of another type");
/// The failure of a candidate the search may not refer to.
pub const INACCESSIBLE: Refusal = Refusal::misfit("inaccessible implicit");
/// The failure of a candidate that would make the search diverge.
pub const DIVERGING: Refusal = Refusal::misfit("diverging implicit");
/// The failure of a candidate that is no implicit value of the searched type.
pub const NOT_IMPLICIT: Refusal = Refusal::misfit("not an implicit value");
/// The failure of a search that finds no candidate.
pub const NOT_FOUND: Refusal = Refusal::misfit("no implicit argument").reported_as(MISSING_GIVEN);
/// The failure of a nested search for a type any value fits, as `B` of `[B] => (B) => T[Int]`; its
/// candidate fails as by an ambiguity (dotty's `TooUnspecific`).
pub const TOO_UNSPECIFIC: Refusal =
    Refusal::misfit("implicit argument of an underspecified type").reported_as(MISSING_GIVEN);
/// The failure of every further candidate once a search tried too many; it ends a ranking without a
/// result (dotty's `ImplicitSearchTooLargeFailure`).
pub const SEARCH_TOO_LARGE: Refusal = Refusal::misfit("implicit search too large");
/// The failure of a view candidate that is no conversion.
pub const NOT_CONVERSION: Refusal = Refusal::misfit("not a conversion");
/// The failure of a conversion that does not take the tree.
pub const CONVERSION_OF_OTHER_TYPE: Refusal = Refusal::misfit("conversion of another type");
/// The failure of a conversion whose result does not fit the goal.
pub const CONVERSION_TO_OTHER_TYPE: Refusal = Refusal::misfit("conversion to another type");
/// The failure of a candidate applied to a type argument outside its bounds.
pub const OUTSIDE_BOUNDS: Refusal =
    Refusal::misfit("type argument outside its bounds").reported_as(OUTSIDE_BOUND);
/// As `OUTSIDE_BOUNDS`, where a type parameter in scope is involved, whose own bounds may relate it.
pub const OUTSIDE_GENERIC_BOUNDS: Refusal =
    Refusal::misfit("type argument outside bounds with type parameters").reported_as(OUTSIDE_BOUND);

/// The failure of the search for a mirror of other element types or labels than those asked for; a
/// default argument does not take its place.
pub const OTHER_ELEMENTS: Refusal =
    Refusal::misfit("Mirror whose element types or labels mismatch the expected ones");

/// The failure of a Scala 2 macro, whose call is an error.
pub const SCALA2_MACRO: Refusal = Refusal::misfit("implicit Scala 2 macro");

/// The misfits, each the failure of one candidate.
pub const MISFITS: [Refusal; 14] = [
    OTHER_TYPE,
    INACCESSIBLE,
    DIVERGING,
    NOT_IMPLICIT,
    NOT_FOUND,
    TOO_UNSPECIFIC,
    SEARCH_TOO_LARGE,
    NOT_CONVERSION,
    CONVERSION_OF_OTHER_TYPE,
    CONVERSION_TO_OTHER_TYPE,
    OUTSIDE_BOUNDS,
    OUTSIDE_GENERIC_BOUNDS,
    OTHER_ELEMENTS,
    SCALA2_MACRO,
];
