//! Mismatches the typer decides with less than dotty, refused rather than reported as errors.

use super::Typer;
use super::type_ops::{CONTEXT_FUNCTION, FUNCTION};
use tasty::tags::SEALED;
use tasty::{Kind, Type, TypeId};

impl Typer<'_> {
    /// Checks whether `found` or `pt` holds a type whose conformance the typer decides with less
    /// than dotty:
    /// - `pt` a match type stuck at a case where the scrutinee's or the pattern's class is sealed
    ///   and its children are not recorded yet, as `M[S[N]]` at `case Z => …` with
    ///   `sealed trait Z` typed later in another scope: dotty decides the disjointness by them;
    /// - a type member selected on a path of an intersection type, as `vi.A` of
    ///   `vi: IntV & c.type`, whose infos dotty intersects;
    /// - a closure against a dependent function type, a parameter against a skolem of its type,
    ///   and a wildcard argument against an open type variable, which dotty captures.
    pub fn mismatch_beyond_typer(&mut self, found: TypeId, pt: TypeId) -> bool {
        self.stuck_at_sealed(pt)
            || [found, pt].into_iter().any(|t| self.member_of_intersection_path(t))
            || self.closure_of_dependent_function(found, pt)
            || self.param_of_skolem(found, pt)
            || self.wildcard_for_open_var(found, pt)
    }

    /// Checks whether `pt` is a dependent function type, a function type refined by its `apply`,
    /// and `found` a plain or context function type, as a closure typed against
    /// `(q: Q) ?=> q.Expr[Double]`.
    fn closure_of_dependent_function(&mut self, found: TypeId, pt: TypeId) -> bool {
        let Type::Refined(_, name, _) = *self.u.ty(pt) else { return false };
        let widened = self.u.widen(found);
        self.u.name(name) == names::nme::APPLY
            && [FUNCTION, CONTEXT_FUNCTION]
                .into_iter()
                .any(|f| self.types().applied_function(widened, f).is_some())
    }

    /// Checks whether `pt` is a skolem and `found` a parameter of its underlying type, as the
    /// parameter of the eta-expansion of `g(new A())` of `def g(x: A)(y: x.type)`.
    fn param_of_skolem(&mut self, found: TypeId, pt: TypeId) -> bool {
        let Type::Skolem(_, underlying) = *self.u.ty(pt) else { return false };
        let is_param = self.u.sym_of(found).is_some_and(|s| self.u.symbol(s).kind == Kind::Param);
        is_param && self.u.widen(found) == self.u.widen(underlying)
    }

    /// Checks whether `found` has a wildcard argument where `pt`, of the same type constructor,
    /// has an open type variable, as `bound: Bound[U, ? >: T]` for `Bound[A, B]` of
    /// `bad[B <: A](bound: Bound[A, B], b: B)`, whose wildcard dotty captures as `bound.B`.
    fn wildcard_for_open_var(&mut self, found: TypeId, pt: TypeId) -> bool {
        let widened = self.u.widen(found);
        let (Some((c1, args1)), Some((c2, args2))) = (self.u.applied(widened), self.u.applied(pt)) else {
            return false;
        };
        let (args1, args2) = (args1.to_vec(), args2.to_vec());
        c1 == c2
            && args1.iter().zip(&args2).any(|(&a, &b)| {
                matches!(self.u.ty(a), Type::Bounds(..)) && matches!(self.u.ty(b), Type::Var(_))
            })
    }

    fn stuck_at_sealed(&mut self, pt: TypeId) -> bool {
        let Some(stuck) = self.u.stuck_case(pt) else { return false };
        let case = match *self.u.ty(stuck.case) {
            Type::Lambda { result, .. } => result,
            _ => stuck.case,
        };
        let Type::MatchCase(pat, _) = *self.u.ty(case) else { return false };
        [stuck.scrutinee, pat].into_iter().any(|t| {
            let tycon = self.u.applied(t).map_or(t, |(tycon, _)| tycon);
            self.u
                .class_symbol(tycon)
                .is_some_and(|c| self.u.symbol(c).flags.has(SEALED) && !self.u.knows_children(c))
        })
    }

    fn member_of_intersection_path(&mut self, t: TypeId) -> bool {
        self.u.any_part_mut(t, &mut |u, part| {
            let prefix = match *u.ty(part) {
                Type::TypeRef(prefix, _) => prefix,
                Type::Sym(Some(prefix), s) if u.is_type_symbol(s) => prefix,
                _ => return false,
            };
            let widened = u.widen(prefix);
            matches!(u.ty(widened), Type::And(..))
        })
    }
}
