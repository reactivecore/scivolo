// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! `TypeRepr.classSymbol` and `TypeRepr.baseClasses` (dotty's `Type.classSymbol` and
//! `Type.baseClasses`).

use super::Reflect;
use super::reflect_type_shapes::{Lambdas, Shape};
use crate::typer::Refusal;
use tasty::tags::TRAIT;
use tasty::{SymbolId, Type, TypeId};

/// The refusal of a type nested deeper than the step limit.
const TOO_DEEP: Refusal = Refusal::gap("the class of a type through more nested proxies than the step limit");

impl Reflect<'_> {
    /// `TypeRepr.classSymbol` (dotty's `Type.classSymbol`): the least class `t` is an instance of,
    /// through aliases, upper bounds, singletons, refinements and type lambdas; an opaque type
    /// inside its scope or through the `this` of its owner as its right-hand side (`Int` for `Id`
    /// in `object O { opaque type Id = Int }`), elsewhere as its upper bound; of an intersection
    /// the class deriving from the other's, `None` for unrelated ones; of a union that of its join
    /// (`Matchable` for `Int | String`). `None` for method types. A reference to a parameter of one
    /// of `lambdas`, the lambda types around `t`, is of the class of its bound or type. Refuses
    /// unresolved types and unions whose join is not known.
    pub fn class_symbol(&mut self, t: TypeId, mut lambdas: Lambdas) -> Result<Option<SymbolId>, Refusal> {
        self.class_within(t, &mut lambdas, tasty::MAX_STEPS)
    }

    /// `TypeRepr.baseClasses` (dotty's `Type.baseClasses`): the linearization of the class `t`
    /// stands for as `class_symbol` finds it; of an intersection its right side's classes not in
    /// its left side's first, of a union those of both sides. Refuses unresolved types.
    pub fn base_classes(&mut self, t: TypeId, mut lambdas: Lambdas) -> Result<Vec<SymbolId>, Refusal> {
        self.bases_within(t, &mut lambdas, tasty::MAX_STEPS)
    }

    /// Finds the class whose members are all those of `t`: that of `class_symbol`, `None` where a
    /// refinement, an intersection or a union is passed.
    pub fn sole_class(&mut self, t: TypeId) -> Option<SymbolId> {
        let end = self.without_proxies(t);
        self.u.sym_of(end).or_else(|| self.u.resolve_ref(end)).filter(|&s| self.u.is_class(s))
    }

    /// Finds the class whose declarations are those of `t` (dotty's `Type.decls`): that of
    /// `sole_class`, of a refinement that of the type it refines.
    pub fn declaring_class(&mut self, t: TypeId) -> Option<SymbolId> {
        let mut end = self.without_proxies(t);
        while let Type::Refined(parent, ..) = *self.u.ty(end) {
            end = self.without_proxies(parent);
        }
        self.sole_class(end)
    }

    fn class_within(
        &mut self,
        t: TypeId,
        lambdas: &mut Lambdas,
        steps: u32,
    ) -> Result<Option<SymbolId>, Refusal> {
        let steps = steps.checked_sub(1).ok_or(TOO_DEEP)?;
        match self.class_shape(t, lambdas)? {
            Shape::Class(c) => Ok(Some(c)),
            Shape::Under(u) => self.class_within(u, lambdas, steps),
            Shape::None => Ok(None),
            Shape::And(l, r) => {
                let depth = lambdas.len();
                let left = self.class_within(l, lambdas, steps)?;
                lambdas.truncate(depth);
                let right = self.class_within(r, lambdas, steps)?;
                Ok(match (left, right) {
                    (Some(l), Some(r)) if self.is_sub_class(l, r) => Some(l),
                    (Some(l), Some(r)) if self.is_sub_class(r, l) => Some(r),
                    _ => None,
                })
            }
            Shape::Or(l, r) => {
                let nothing = Some(self.u.defn().nothing);
                let depth = lambdas.len();
                let left = self.class_within(l, lambdas, steps)?;
                lambdas.truncate(depth);
                if left == nothing {
                    return self.class_within(r, lambdas, steps);
                }
                if self.class_within(r, lambdas, steps)? == nothing {
                    return Ok(left);
                }
                let bounded = self.without_params(t, lambdas);
                let join = self.u.join(bounded).filter(|&j| j != bounded);
                let join =
                    join.ok_or(Refusal::gap("TypeRepr.classSymbol of a union without a known join"))?;
                self.class_within(join, lambdas, steps)
            }
        }
    }

    /// Forms union `t` with the parameters of `lambdas` in it replaced by their upper bounds, as
    /// `Any | Null` for `X | Null` in `[X] =>> X | Null`.
    fn without_params(&mut self, t: TypeId, lambdas: &Lambdas) -> TypeId {
        if let Type::Or(l, r, soft) = *self.u.ty(t) {
            let (l, r) = (self.without_params(l, lambdas), self.without_params(r, lambdas));
            return self.u.intern_type(Type::Or(l, r, soft));
        }
        match self.lambda_param_bounds(t, lambdas) {
            Some(bounds) => {
                let upper = self.u.bounds(bounds).map_or(bounds, |(_, hi)| hi);
                self.without_params(upper, lambdas)
            }
            None => t,
        }
    }

    fn bases_within(
        &mut self,
        t: TypeId,
        lambdas: &mut Lambdas,
        steps: u32,
    ) -> Result<Vec<SymbolId>, Refusal> {
        let steps = steps.checked_sub(1).ok_or(TOO_DEEP)?;
        let (l, r, and) = match self.class_shape(t, lambdas)? {
            Shape::Class(c) => return Ok(self.u.linearization(c)),
            Shape::Under(u) => return self.bases_within(u, lambdas, steps),
            Shape::None => return Ok(Vec::new()),
            Shape::And(l, r) => (l, r, true),
            Shape::Or(l, r) => (l, r, false),
        };
        let depth = lambdas.len();
        let left = self.bases_within(l, lambdas, steps)?;
        lambdas.truncate(depth);
        let mut right = self.bases_within(r, lambdas, steps)?;

        let shared = right.iter().position(|c| left.contains(c) && !self.u.symbol(*c).flags.has(TRAIT));
        let rest = right.split_off(shared.unwrap_or(right.len()));
        right.retain(|c| left.contains(c) != and);
        right.extend(if and { left } else { rest });
        Ok(right)
    }

    /// Whether class `c` is `base` or a subclass, as `Nothing` and `Null` without safe nulls are
    /// of every class (dotty's `isSubClass`).
    fn is_sub_class(&mut self, c: SymbolId, base: SymbolId) -> bool {
        let (d, safe) = (self.u.defn(), self.u.null_mode().safe);
        self.u.derives_from(c, base) || c == d.nothing || c == d.null && !safe && base != d.nothing
    }
}
