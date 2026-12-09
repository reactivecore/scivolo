//! Whether the match types and compile-time operations of type trees reduce, or stay unreduced
//! as dotty keeps them.

use super::Typer;
use tasty::tags::{FINAL, OBJECT};
use tasty::{Kind, Type, TypeId};

impl Typer<'_> {
    /// Whether compile-time operation `tycon[args]` normalizes or, referring to an abstract type,
    /// a value's singleton type or a wildcard, stays as dotty keeps it.
    pub fn folds(&mut self, tycon: TypeId, args: &[TypeId]) -> bool {
        let op = self.u.intern_applied(tycon, args);
        self.u.try_normalize(op).is_some()
            || self.refers_to_abstract(op, true)
            || args.iter().any(|&a| self.u.bounds(a).is_some())
    }

    /// Whether `t` is a match type that refers to no type parameter, parameter or abstract type,
    /// takes no `this` of a class that may be extended, and does not reduce, though not for
    /// certain as dotty keeps it.
    pub fn is_ground_match(&mut self, t: TypeId) -> bool {
        let dealiased = self.u.dealias(t);
        if !matches!(self.u.ty(dealiased), Type::Match { .. }) || self.u.try_normalize(t).is_some() {
            return false;
        }
        let args = self.u.applied(t).map(|(_, args)| args.to_vec()).unwrap_or_default();
        let open_this = args.into_iter().any(|a| match self.u.this_of(a) {
            Some(c) => self.u.class_symbol(c).is_some_and(|c| {
                let flags = self.u.symbol(c).flags;
                !flags.has(OBJECT) && !flags.has(FINAL)
            }),
            None => false,
        });
        !open_this && !self.refers_to_abstract(t, false) && !self.u.certainly_stuck(t)
    }

    /// Whether `t` is a match type that refers to no type parameter, parameter or type with
    /// distinct bounds, and whose selector matches none of its cases (dotty's `NoMatches`), as
    /// `M[Boolean]` with only `case Int` or `Tuple.Head[EmptyTuple]`.
    pub fn matches_no_case(&mut self, t: TypeId) -> bool {
        let dealiased = self.u.dealias(t);
        let open = self.u.any_part_mut(t, &mut |u, part| {
            let Some(s) = u.sym_of(part) else { return false };
            match u.symbol(s).kind {
                Kind::TypeParam | Kind::Param => true,
                Kind::Type => {
                    let info = u.info(s);
                    u.bounds(info).is_some_and(|(lo, hi)| lo != hi)
                }
                _ => false,
            }
        });
        matches!(self.u.ty(dealiased), Type::Match { .. }) && !open && self.u.matches_no_case(t)
    }

    /// Whether `t` refers to a type parameter, a parameter or an abstract type, also one only a
    /// refinement of its prefix declares, or a value if `values`.
    fn refers_to_abstract(&mut self, t: TypeId, values: bool) -> bool {
        self.u.any_part_mut(t, &mut |u, part| {
            if let Type::TypeRef(prefix, name) = *u.ty(part)
                && u.refinement_named(prefix, name).is_some_and(|i| u.bounds(i).is_some())
            {
                return true;
            }
            let Some(s) = u.sym_of(part) else { return false };
            match u.symbol(s).kind {
                Kind::TypeParam | Kind::Param => true,
                Kind::Val => values,
                Kind::Type => {
                    let info = u.info(s);
                    u.bounds(info).is_some()
                }
                _ => false,
            }
        })
    }
}
