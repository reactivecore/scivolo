// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Whether dotty may convert the tree of a type mismatch by an implicit view, decided by the
//! classes the found and expected types are made of.

use super::Typer;
use super::implicits::Goal;
use crate::ctx::Ctx;
use tasty::{SymbolId, Type, TypeId, TypeVars};

/// The classes an expected type may not be for dotty to search a conversion.
const UNSPECIFIC: [&str; 5] =
    ["scala.Any", "scala.AnyVal", "scala.Matchable", "java.lang.Object", "scala.Unit"];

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

    /// Determines the class of class type `pt`, or outside the cases of a match the classes `pt`
    /// is made of (`target_classes`); `None` where it is made of other types.
    pub fn pt_classes(&mut self, pt: TypeId) -> Option<Vec<SymbolId>> {
        let pt = self.u.dealias(pt);
        if let Some(c) = self.types().direct_class(pt) {
            return Some(vec![c]);
        }
        if !self.outside_cases() {
            return None;
        }
        let mut targets = Vec::new();
        self.types().target_classes(pt, &mut targets).then_some(targets)
    }

    /// Tells whether dotty searches no conversion from `widened` to `pt` (dotty's
    /// `isUnderspecified`, `TooUnspecific`), or the expected type has a special adaptation; a
    /// match alias application that does not reduce, if `stuck_pt`, is specific.
    pub fn unspecific(&mut self, widened: TypeId, pt: TypeId, stuck_pt: bool) -> bool {
        let b = self.u.defn();
        let Some(from) = self.found_classes(widened) else { return true };
        if from.iter().any(|&c| c == b.null || c == b.nothing) {
            return true;
        }
        if stuck_pt {
            return false;
        }
        let Some(targets) = self.pt_classes(pt) else { return true };
        targets.into_iter().any(|to| {
            let full = self.u.full_name(to);
            UNSPECIFIC.contains(&&*full) || full.starts_with("scala.ContextFunction")
        })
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
    /// searches in `ctx`.
    pub fn view_suggested(&mut self, from: TypeId, to: TypeId, ctx: Ctx) -> bool {
        let Some(classes) = self.found_classes(from) else { return true };
        let goal = Goal::Conform(to);
        classes.into_iter().any(|q| self.any_root_member(ctx, |t, d| t.may_view(d, q, goal)))
    }

    /// Tells whether a script base class of a class of `widened` has two parents deriving from a
    /// generic class of `pt` (of `T` for a `T?`), whose base type dotty may compute otherwise or
    /// reject.
    pub fn inherits_twice(&mut self, widened: TypeId, pt: TypeId) -> bool {
        let widened = self.vars_by_bounds(widened);
        let pt = if let Type::Flexible(t) = *self.u.ty(pt) { t } else { pt };
        let mut targets = Vec::new();
        let known = !self.gadt.narrowing(self.u) && self.types().target_classes(pt, &mut targets);
        let (Some(froms), true) = (self.found_classes(widened), known) else {
            return true;
        };
        targets.retain(|&c| !self.u.type_params(c).is_empty());
        for base in froms.into_iter().flat_map(|from| self.u.linearization(from)).collect::<Vec<_>>() {
            if self.u.symbol(base).tree.is_some() {
                continue;
            }
            let parents = self.u.parents(base);
            for &to in &targets {
                let deriving = parents
                    .iter()
                    .filter(|&&p| self.u.class_symbol(p).is_some_and(|c| self.u.derives_from(c, to)));
                if deriving.count() > 1 {
                    return true;
                }
            }
        }
        false
    }

    /// Replaces the open type variables of `t` by their lower bounds, by their upper bounds where
    /// the lower one is `Nothing`, as dotty's view search approximates them (`wildApprox`).
    fn vars_by_bounds(&mut self, t: TypeId) -> TypeId {
        let t = self.zonk(t);
        let nothing = self.u.defn().nothing;
        let constraint = &self.constraint;
        self.u.map_type(t, &mut |u, part| {
            let (lo, hi) = TypeVars::bounds(constraint, u.var(part)?);
            Some(if u.class_symbol(lo) == Some(nothing) { hi } else { lo })
        })
    }

    /// Replaces the open type variables that occur only covariantly in `t` by their upper bounds,
    /// as dotty's `TypeMismatch` shows an expected type (its `reported` map at variance -1); keeps
    /// the others.
    pub fn vars_by_upper_bounds(&mut self, t: TypeId) -> TypeId {
        let t = self.zonk(t);
        let variances = self.types().occurrence_variances(t);
        let constraint = &self.constraint;
        self.u.map_type(t, &mut |u, part| {
            let var = u.var(part)?;
            (variances.get(&var.0) == Some(&1)).then(|| TypeVars::bounds(constraint, var).1)
        })
    }
}
