//! Whether the given `refl` of `<:<` may supply `A =:= B` or `A <:< B`.

use super::Typer;
use super::shown_types::is_concrete_part;
use tasty::{Type, TypeId};

/// The given of `<:<` that supplies `A =:= A`, and so `A <:< B` for each `B` above `A`.
pub const REFL: &str = "scala.<:<$.refl";
const EQUIV: &str = "scala.=:=";
const CONFORMS_CLASS: &str = "scala.<:<";

impl Typer<'_> {
    /// Determines whether `formal`, `A =:= B` or `A <:< B` of closed types, relates types that
    /// are not equal or not subtypes; `None` for another type or one with paths, parameters or
    /// match types.
    pub fn unrelated_args(&mut self, formal: TypeId) -> Option<bool> {
        let (equal, [a, b]) =
            match (self.types().class_args(formal, EQUIV), self.types().class_args(formal, CONFORMS_CLASS)) {
                (Some(args), _) => (true, <[TypeId; 2]>::try_from(args).ok()?),
                (_, Some(args)) => (false, <[TypeId; 2]>::try_from(args).ok()?),
                _ => return None,
            };
        let mut parts = self.type_parts(a);
        parts.extend(self.type_parts(b));
        for part in parts {
            let path = matches!(self.u.ty(part), Type::This(_) | Type::TermRef(..))
                || self.term_symbol(part).is_some();
            if path || !is_concrete_part(self.u, part) {
                return None;
            }
        }
        Some(!self.u.is_subtype(a, b) || equal && !self.u.is_subtype(b, a))
    }
}
