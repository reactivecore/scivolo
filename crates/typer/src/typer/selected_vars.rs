// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Qualifiers of a selection whose type is a type variable without instance.

use super::Typer;
use crate::tpd::TNodeId;
use tasty::{Type, TypeId, TypeVars, VarId};

/// How many type variables, each the upper bound of the one before, `with_open_upper` follows.
const MAX_VAR_CHAIN: u32 = 8;

impl Typer<'_> {
    /// `t`, a type variable without instance but with a lower bound, a flexible one or an alias of
    /// one, as `g.R` of `g: Aux[A, ?B]`, instantiated from below, so that members can be selected on
    /// it (dotty's `couldInstantiateTypeVar`).
    pub fn instantiated_selected(&mut self, t: TypeId) -> TypeId {
        let t = self.zonk(t);
        match self.settles_var(t) {
            true => self.zonk(t),
            false => t,
        }
    }

    /// Instantiates the variable `instantiated_selected` finds in `t`; whether there was one.
    fn settles_var(&mut self, t: TypeId) -> bool {
        let var = match *self.u.ty(t) {
            Type::Flexible(inner) => inner,
            _ => self.u.dealias(t),
        };
        self.u.var(var).is_some_and(|v| {
            self.constraint.instance(v).is_none()
                && self.constraint.has_lower_bound(v, self.constraint.bounds(v).0)
                && self.instantiate_var(v, true).is_ok()
                && self.constraint.instance(v).is_some()
        })
    }

    /// Determines the type of qualifier `qual` that a selection looks up members in: with
    /// `instantiate`, a type variable instantiated as `instantiated_selected` does it, else kept,
    /// so that `result == 6` on `result: T` with `T >: Int` selects `Any.==` (dotty's
    /// `typedSelectWithAdapt`, which instantiates only when no member is found).
    pub fn selected_qualifier_type(&mut self, qual: TNodeId, instantiate: bool) -> TypeId {
        let t = self.tpd.tpe(qual);
        let t = if instantiate { self.instantiated_selected(t) } else { self.zonk(t) };
        self.widen_if_unstable(t)
    }

    /// Intersects `t`, a type variable without instance or an alias of one, as `x.R` of
    /// `x: Aux[?B]`, with the upper bound of the variable, so that the members of `t` are seen from
    /// the base types of the bound, as `v` of `class C[A](val v: A)` for `?B <: C[Int]`; `t` for any
    /// other type and for a variable bounded by `Any` (dotty's `TypeVar.underlying`, which
    /// `asSeenFrom` and `baseType` follow).
    pub fn with_open_upper(&mut self, t: TypeId) -> TypeId {
        let mut upper = t;
        for _ in 0..MAX_VAR_CHAIN {
            let dealiased = self.u.dealias(upper);
            let Some(v) = self.u.var(dealiased) else { break };
            let bound = self.constraint.instance(v).unwrap_or(self.constraint.bounds(v).1);
            upper = self.zonk(bound);
        }
        if upper == t || self.is_exactly_any(upper) {
            return t;
        }
        self.u.intern_type(Type::And(t, upper))
    }

    /// Instantiates the type variable that is the type of qualifier `qual`, widened, as
    /// `instantiated_selected` does; whether there was one (dotty's `tryInstantiateTypeVar`). Another
    /// one can follow, as `?B` once `?A` is `x.R` of `x: Aux[Int, ?B]`.
    pub fn instantiates_selected(&mut self, qual: TNodeId) -> bool {
        let t = self.tpd.tpe(qual);
        let t = self.u.widen(t);
        let open = self.zonk(t);
        self.settles_var(open)
    }

    /// Finds the variables that have a type member in lower bound `lo` of `v` which stands for `v`, as
    /// `(s) >: W[?T]` for `?T >: s.St`, and joins the other parts of `lo`.
    pub fn without_own_members(&mut self, v: VarId, lo: TypeId) -> (Vec<VarId>, TypeId) {
        let (mut values, mut rest) = (Vec::new(), Vec::new());
        for part in self.u.operands(lo, true) {
            match self.value_of_member(part, v) {
                Some(value) => values.push(value),
                None => rest.push(part),
            }
        }
        if values.is_empty() {
            return (values, lo);
        }
        (values, rest.into_iter().reduce(|a, b| self.u.lub(a, b)).unwrap_or(tasty::NOTHING))
    }

    /// Finds the variable without instance that `member` is a type member of, if the member is `v`
    /// for the variable's lower bound.
    fn value_of_member(&mut self, member: TypeId, v: VarId) -> Option<VarId> {
        let (Type::Sym(Some(prefix), _) | Type::TypeRef(prefix, _)) = *self.u.ty(member) else { return None };
        let value = self.u.var(prefix).filter(|&w| self.constraint.instance(w).is_none())?;
        let below = self.constraint.bounds(value).0;
        let selected = match *self.u.ty(member) {
            Type::Sym(_, s) => Type::Sym(Some(below), s),
            Type::TypeRef(_, name) => Type::TypeRef(below, name),
            _ => return None,
        };
        let selected = self.u.intern_type(selected);
        let stands_for = self.zonk(selected);
        let stands_for = self.u.dealias(stands_for);
        (self.u.var(stands_for) == Some(v)).then_some(value)
    }

    /// Instantiates from below the first type variable with a lower bound in the type of `qual`,
    /// the qualifier of a call that failed, as the `?A` of `K(1).m(f)` for `class K[A](x: A)`;
    /// whether there was one (dotty's `couldInstantiateTypeVar` with `applied`).
    pub fn instantiates_applied(&mut self, qual: TNodeId) -> bool {
        let t = self.tpd.tpe(qual);
        let t = self.u.widen(t);
        self.instantiates_in(t)
    }

    /// Instantiates a type variable of `t` as `instantiates_applied` does.
    fn instantiates_in(&mut self, t: TypeId) -> bool {
        let t = self.zonk(t);
        let t = self.u.dealias(t);
        if self.u.var(t).is_some() {
            return self.instantiated_selected(t) != t;
        }
        match *self.u.ty(t) {
            Type::Applied(..) => {
                let Some((tycon, args)) = self.u.applied(t) else { return false };
                let args = args.to_vec();
                self.instantiates_in(tycon) || args.into_iter().any(|a| self.instantiates_in(a))
            }
            Type::Refined(parent, ..) | Type::Annotated(parent, _) => self.instantiates_in(parent),
            Type::And(a, b) | Type::Or(a, b, _) => self.instantiates_in(a) || self.instantiates_in(b),
            _ => false,
        }
    }
}
