// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Whether `null` is a value of a match's selector type, as the unreachable-case check sees it.

use super::Typer;
use tasty::{NOTHING, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Whether `null` is a value of selector type `t` (dotty's `isNullableClass` of its
    /// `classSymbol`): without explicit nulls, as `is_nullable`, as for `String`, `Any`, a type
    /// parameter or `Option[Int]`, not for `Int`, `None.type`, `Int | Long`, `A & B` of unrelated
    /// traits or `String | StringBuilder`, which share no class deriving from all their others;
    /// with them, as `has_null_explicitly`.
    pub fn is_nullable_selector(&mut self, t: TypeId) -> bool {
        if self.explicit_nulls { self.has_null_explicitly(t) } else { self.is_nullable(t) }
    }

    /// Whether `null` is a value of type `t` under explicit nulls: a Java type `T?`, a union
    /// with such an operand, `Any`, `Matchable` or `Null`.
    pub fn has_null_explicitly(&mut self, t: TypeId) -> bool {
        match *self.u.ty(t) {
            Type::Flexible(_) => true,
            Type::Or(a, b, _) => self.has_null_explicitly(a) || self.has_null_explicitly(b),
            _ => {
                let d = self.u.defn();
                self.u.class_symbol(t).is_some_and(|c| c == d.any || c == d.matchable || c == d.null)
            }
        }
    }

    /// Whether `null` is a value of type `t` without explicit nulls: its base classes have one
    /// class deriving from all others, neither a value class, an object nor `Nothing`.
    fn is_nullable(&mut self, t: TypeId) -> bool {
        let classes = self.base_classes(t);
        let mut dominators = Vec::new();
        for &c in &classes {
            if !classes.iter().any(|&d| d != c && self.u.derives_from(d, c)) {
                dominators.push(c);
            }
        }
        let [c] = dominators[..] else { return false };
        let any_val = self.u.defn().any_val;
        let value = any_val.is_some_and(|v| self.u.derives_from(c, v));
        !value && !self.u.is_module_class(c) && c != self.u.defn().nothing
    }

    /// The base classes of `t` (dotty's `orBaseClasses`): of a union those its operands share,
    /// but those of its other operand where one is `Nothing`; of an intersection those of either
    /// operand; of a type without a class `Any`.
    fn base_classes(&mut self, t: TypeId) -> Vec<SymbolId> {
        match *self.u.ty(t) {
            Type::Or(NOTHING, x, _) | Type::Or(x, NOTHING, _) => self.base_classes(x),
            Type::Or(a, b, _) => {
                let shared = self.base_classes(b);
                self.base_classes(a).into_iter().filter(|c| shared.contains(c)).collect()
            }
            Type::And(a, b) => {
                let mut classes = self.base_classes(a);
                let more = self.base_classes(b);
                classes.extend(more.into_iter().filter(|c| !classes.contains(c)).collect::<Vec<_>>());
                classes
            }
            _ => match self.u.class_symbol(t) {
                Some(c) => self.u.linearization(c),
                None => vec![self.u.defn().any],
            },
        }
    }
}
