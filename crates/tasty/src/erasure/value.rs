// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//! Semi-erasure (dotty's `valueErasure`): a value class's value as `Erased::Value`, its class
//! with the erasure of its underlying value.

use super::Erased;
use crate::types::{Type, TypeId};
use crate::{Kind, MAX_STEPS, SymbolId, Universe};

impl Erased {
    /// The erasure Scala Native's backend sees: a value class's value as its underlying value.
    pub fn full(self) -> Erased {
        match self {
            Erased::Value(_, underlying) => *underlying,
            e => e,
        }
    }
}

impl Universe {
    /// The semi-erasure of `t`: `Value` for a value class, also as `this.type`, other than a
    /// by-name type, else its erasure; `this` of a class with a self type as that type's erasure.
    pub fn erase_value(&mut self, t: TypeId) -> Erased {
        match *self.ty(t) {
            Type::This(class) => {
                return match self.erase_self_type(class) {
                    Some(e) => e,
                    None => self.erase_value(class),
                };
            }
            Type::ByName(_) => return self.erase(t),
            _ => {}
        }
        let widened = self.widen_annotated(t);
        match self.erased_value_class(widened) {
            Some(c) => Erased::Value(self.erased_class_name(c), Box::new(self.erase(widened))),
            None => self.erase(t),
        }
    }

    /// The erasure of `t` where values are boxed: a value class, also as `x.type` of a value `x` of
    /// it, as itself, `c.this` as `c` or, for a class with a self type, as that type.
    pub fn erase_boxed(&mut self, t: TypeId) -> Erased {
        let widened = match *self.ty(t) {
            Type::This(c) => return self.erase_self_type(c).unwrap_or_else(|| self.erase_boxed(c)),
            Type::ByName(_) => t,
            _ => self.widen_annotated(t),
        };
        match self.erased_value_class(widened) {
            Some(c) => Erased::Class(self.erased_class_name(c)),
            None => self.erase(t),
        }
    }

    /// The erasure of `c.this` for class type `c` with a given self type: that of the self type
    /// (dotty's `ThisType.underlying` before erasure); `None` for a class without one.
    pub fn erase_self_type(&mut self, c: TypeId) -> Option<Erased> {
        let k = self.class_symbol(c).filter(|&k| self.given_self_type(k).is_some())?;
        let self_type = self.self_type(k);
        Some(self.erase(self_type))
    }

    /// Determines how a signature names erased type `e` (dotty's `sigName` of a `JavaArrayType`):
    /// an array's element of a value class as the erasure of that class's underlying value, as
    /// `Double[]` for `Array[Meters]` with `class Meters(val value: Double) extends AnyVal`; at
    /// run time the array still holds `Meters`.
    pub fn sig_erasure(&mut self, e: Erased) -> Erased {
        let Erased::Array(elem) = e else { return e };
        let elem = match *elem {
            Erased::Class(name) => match self.class_of_binary_name(&name).and_then(|c| self.underlying(c)) {
                Some(value) => self.erase_bare_underlying(value),
                None => Erased::Class(name),
            },
            elem => self.sig_erasure(elem),
        };
        Erased::Array(Box::new(elem))
    }

    /// Erases the underlying `value` of a value class referred to without type arguments
    /// (dotty's `eraseDerivedValueClass`): boxed if a primitive of a type parameter's bound,
    /// `Unit` as `BoxedUnit`.
    fn erase_bare_underlying(&mut self, value: SymbolId) -> Erased {
        let info = self.info(value);
        let generic = self.referenced(info).is_some_and(|p| self.symbol(p).kind == Kind::TypeParam);
        match self.erase(info) {
            e if generic && e.is_primitive() => super::special::boxed(e),
            e => e.boxing_unit(),
        }
    }

    /// The value class `t` refers to, if any; of a refinement, that of its parent; of an abstract
    /// type or type parameter bounded by one, as `T <: K { type V = Int }`, that of its bound; of an
    /// intersection, that of either side (dotty's `erasedGlb` ranks value classes first), as
    /// `Meters` of `m.type & A` for `m: Meters`; of a union with `Nothing`, that of the other side
    /// (dotty's `erasedLub`).
    pub fn value_class(&mut self, t: TypeId) -> Option<SymbolId> {
        self.value_class_seen(t, Universe::dealias)
    }

    /// The value class `t` erases from: its `value_class` seen through opaque types, as `erase`
    /// sees through them also where they are hidden.
    pub fn erased_value_class(&mut self, t: TypeId) -> Option<SymbolId> {
        self.value_class_seen(t, Universe::dealias_opaque)
    }

    /// Finds the value class of `t` with `t` and its sides, widened, dealiased by `dealias`.
    fn value_class_seen(
        &mut self,
        t: TypeId,
        dealias: fn(&mut Universe, TypeId) -> TypeId,
    ) -> Option<SymbolId> {
        let dealiased = dealias(self, t);
        match *self.ty(dealiased) {
            Type::And(a, b) => {
                let (a, b) = (self.widen_annotated(a), self.widen_annotated(b));
                let left = self.value_class_seen(a, dealias);
                return left.or_else(|| self.value_class_seen(b, dealias));
            }
            Type::Refined(parent, ..) | Type::Rec(_, parent) => {
                let parent = self.widen_annotated(parent);
                return self.value_class_seen(parent, dealias);
            }
            Type::Or(a, b, _) => {
                let (a, b) = (self.widen_annotated(a), self.widen_annotated(b));
                return match (self.erases_to_nothing(a), self.erases_to_nothing(b)) {
                    (_, true) => self.value_class_seen(a, dealias),
                    (true, _) => self.value_class_seen(b, dealias),
                    _ => None,
                };
            }
            _ => {}
        }
        let tycon = self.applied(dealiased).map_or(dealiased, |(c, _)| c);
        if let Some(c) = self.sym_of(tycon).filter(|&c| self.symbol(c).kind == Kind::Class) {
            return self.underlying(c).is_some().then_some(c);
        }
        if let Some(upper) = self.upper_step(dealiased).filter(|&u| u != dealiased) {
            let upper = self.widen_annotated(upper);
            return self.value_class_seen(upper, dealias);
        }
        self.class_symbol(dealiased).filter(|&c| self.underlying(c).is_some())
    }

    /// Widens `t` (`widen`), also under annotations, as `m.type @uncheckedStable` to `Meters`.
    fn widen_annotated(&mut self, mut t: TypeId) -> TypeId {
        for _ in 0..MAX_STEPS {
            t = match *self.ty(t) {
                Type::Annotated(annotated, _) => annotated,
                _ => match self.widen(t) {
                    widened if widened == t => return t,
                    widened => widened,
                },
            };
        }
        t
    }

    /// Whether `t` erases to `Nothing`, a union if both sides do.
    fn erases_to_nothing(&mut self, t: TypeId) -> bool {
        let dealiased = self.dealias(t);
        match *self.ty(dealiased) {
            Type::Or(a, b, _) => self.erases_to_nothing(a) && self.erases_to_nothing(b),
            _ => self.erase(dealiased) == Erased::Nothing,
        }
    }
}
