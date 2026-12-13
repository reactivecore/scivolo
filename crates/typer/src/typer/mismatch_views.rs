// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Whether dotty may convert the tree of a type mismatch by an implicit view, decided by the
//! classes the found and expected types are made of.

use super::Typer;
use super::implicits::Goal;
use crate::ctx::Ctx;
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Tells whether no case of a match is being typed, where GADT bounds the typer may lack
    /// could make more types conform.
    pub fn outside_cases(&self) -> bool {
        self.gadt.cases == 0 && !self.gadt.narrowing(self.u)
    }

    /// Determines the classes found type `t` is made of: its class, those of the operands of an
    /// intersection or a union, of the parent of a refinement, of the widened type of a singleton,
    /// and outside the cases of a match the class of an abstract type's upper bound; `None` where
    /// one part has none.
    pub fn found_classes(&mut self, t: TypeId) -> Option<Vec<SymbolId>> {
        let t = self.u.dealias(t);
        if let Some(c) = self.types().direct_class(t) {
            return Some(vec![c]);
        }
        let singleton = self.u.is_singleton(t);
        match *self.u.ty(t) {
            Type::And(a, b) | Type::Or(a, b, _) => {
                let mut classes = self.found_classes(a)?;
                classes.extend(self.found_classes(b)?);
                Some(classes)
            }
            Type::Refined(p, ..) | Type::Annotated(p, _) | Type::Rec(_, p) => self.found_classes(p),
            _ if singleton => {
                let widened = self.u.widen(t);
                if widened == t { None } else { self.found_classes(widened) }
            }
            _ if self.outside_cases() => self.u.class_symbol(t).map(|c| vec![c]),
            _ => None,
        }
    }

    /// Tells whether dotty searches no conversion from `widened` to `pt` (`TooUnspecific`): `pt`
    /// is `AnyRef` or `AnyVal`, or, but for `| Null`, `Any` or `AnyRef`, or `widened` is `Null`
    /// or `Nothing` (dotty's `adaptToSubType` and `isUnderspecified`).
    pub fn too_unspecific(&mut self, widened: TypeId, pt: TypeId) -> bool {
        let b = self.u.defn();
        if matches!(self.u.class_symbol(widened), Some(c) if c == b.null || c == b.nothing) {
            return true;
        }
        let pt = self.u.dealias(pt);
        let class = self.types().direct_class(pt);
        if class.is_some_and(|c| c == b.any_ref || c == b.object || Some(c) == b.any_val) {
            return true;
        }
        let Type::Or(l, r, _) = *self.u.ty(pt) else { return false };
        let null = |t: &mut Self, x: TypeId| t.types().direct_class(x) == Some(b.null);
        let other = match (null(self, l), null(self, r)) {
            (false, true) => self.u.dealias(l),
            (true, false) => self.u.dealias(r),
            _ => return false,
        };
        let class = self.types().direct_class(other);
        class.is_some_and(|c| c == b.any || c == b.any_ref || c == b.object)
    }

    /// Tells whether an implicit in the unit, the implicit scope of `from` or `to`, or an object
    /// dotty's import suggestions search may convert `from`, by one of its `found_classes`, to `to`;
    /// in the code of `typeChecks`, whose messages are dropped, an implicit of `ctx` or of those
    /// implicit scopes.
    pub fn view_may_apply(&mut self, from: TypeId, to: TypeId, ctx: Ctx) -> bool {
        let Some(classes) = self.found_classes(from) else { return true };
        let goal = Goal::Conform(to);
        let (Ok(mut scope), Ok(to_scope)) = (self.implicit_scope(from), self.implicit_scope(to)) else {
            return true;
        };
        scope.extend(to_scope);
        if self.checked_code.is_some() {
            let Ok(visible) = self.contextual_implicits(ctx, &mut |_, _| true) else { return true };
            scope.extend(visible.into_iter().flatten());
            return classes.into_iter().any(|q| scope.iter().any(|c| self.may_view(c.sym, q, goal)));
        }
        if self.script_may_supply(None) {
            return true;
        }
        classes.into_iter().any(|q| {
            scope.iter().any(|c| self.may_view(c.sym, q, goal))
                || self.any_root_member(ctx, |t, d| t.may_view(d, q, goal))
        })
    }

    /// Tells whether dotty's message of a type mismatch may suggest importing an implicit that
    /// converts `from`, by one of its `found_classes`, to `to`: one of an object `any_root_member`
    /// searches in `ctx`, or a value of a type with an `apply` member there.
    pub fn view_suggested(&mut self, from: TypeId, to: TypeId, ctx: Ctx) -> bool {
        let Some(classes) = self.found_classes(from) else { return true };
        let goal = Goal::Conform(to);
        classes
            .into_iter()
            .any(|q| self.any_root_member(ctx, |t, d| t.may_view(d, q, goal) || t.applies_as_view(d, q, to)))
    }
}
