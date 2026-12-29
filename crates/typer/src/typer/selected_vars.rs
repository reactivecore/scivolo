// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Qualifiers of a selection whose type is a type variable without instance.

use super::Typer;
use crate::tpd::TNodeId;
use tasty::{Type, TypeId, TypeVars};

/// How many type variables, each the upper bound of the one before, `with_open_upper` follows.
const MAX_VAR_CHAIN: u32 = 8;

impl Typer<'_> {
    /// `t`, a type variable without instance but with a lower bound, a flexible one or an alias of
    /// one, as `g.R` of `g: Aux[A, ?B]`, instantiated from below, so that members can be selected on
    /// it (dotty's `couldInstantiateTypeVar`).
    pub fn instantiated_selected(&mut self, t: TypeId) -> TypeId {
        let t = self.zonk(t);
        let var = match *self.u.ty(t) {
            Type::Flexible(inner) => inner,
            _ => self.u.dealias(t),
        };
        if let Some(v) = self.u.var(var)
            && self.constraint.bounds(v).0 != tasty::NOTHING
            && self.instantiate_var(v, true).is_ok()
        {
            return self.zonk(t);
        }
        t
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

    /// Instantiates the type variable that is the type of qualifier `qual`, as
    /// `instantiated_selected` does; whether there was one (dotty's `tryInstantiateTypeVar`).
    pub fn instantiates_selected(&mut self, qual: TNodeId) -> bool {
        let t = self.tpd.tpe(qual);
        let open = self.zonk(t);
        self.instantiated_selected(open) != open
    }
}
