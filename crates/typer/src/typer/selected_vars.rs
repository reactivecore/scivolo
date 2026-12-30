// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Qualifiers of a selection whose type is a type variable without instance.

use super::Typer;
use crate::tpd::TNodeId;
use tasty::{Type, TypeId, TypeVars};

impl Typer<'_> {
    /// `t`, a type variable without instance but with a lower bound, or a flexible one,
    /// instantiated from below, so that members can be selected on it (dotty's `isFullyDefined`
    /// with `ForceDegree.failBottom` in `typedSelect`).
    pub fn instantiated_selected(&mut self, t: TypeId) -> TypeId {
        let t = self.zonk(t);
        let var = match *self.u.ty(t) {
            Type::Flexible(inner) => inner,
            _ => t,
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

    /// Instantiates the type variable that is the type of qualifier `qual`, as
    /// `instantiated_selected` does; whether there was one (dotty's `tryInstantiateTypeVar`).
    pub fn instantiates_selected(&mut self, qual: TNodeId) -> bool {
        let t = self.tpd.tpe(qual);
        let open = self.zonk(t);
        self.instantiated_selected(open) != open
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
