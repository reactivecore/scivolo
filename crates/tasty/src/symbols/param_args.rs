// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Class type parameters selected on a prefix, as `x.T` (dotty's `argForParam`, `argDenot`).

use super::{Kind, SymbolId, Universe};
use crate::types::TypeId;

impl Universe {
    /// The argument, a wildcard's bounds among them, that the base type of `prefix`, other than
    /// `this`, gives class type parameter `p` (dotty's `argForParam`).
    pub fn arg_for_param(&mut self, prefix: TypeId, p: SymbolId) -> Option<TypeId> {
        if self.symbol(p).kind != Kind::TypeParam || self.this_of(prefix).is_some() {
            return None;
        }
        let class = self.symbol(p).owner.filter(|&c| self.symbol(c).kind == Kind::Class)?;
        let index = self.type_params(class).iter().position(|&q| q == p)?;
        let widened = self.widen(prefix);
        let base = self.base_type(widened, class)?;
        self.merged_base_arg(base, index, self.symbol(p).variance())
    }

    /// Determines the alias that only `prefix` gives `s`: for a class type parameter its
    /// wildcard's, else the one by which the class of `prefix` overrides an abstract type.
    pub fn alias_through_prefix(&mut self, prefix: TypeId, s: SymbolId) -> Option<TypeId> {
        self.wildcard_param_alias(prefix, s).or_else(|| self.overriding_alias(prefix, s))
    }

    /// Determines the alias `prefix.p` has when the base type of `prefix` gives class type
    /// parameter `p` a wildcard (dotty's `argDenot`): the upper bounds of both for a covariant `p`
    /// without lower bound, as `Any` for `A` of `Option[?]`, the lower bounds for a contravariant
    /// `p` without upper bound; the bound of `p` as seen from `prefix`, as `Template[x.T]` for
    /// `x.T` of `x: Template[?]` and `Template[+T <: Template[T]]`; none for `prefix.p` inside
    /// its own computation, as `x.N` of `x: Node[? <: Node[?]]` in `Node[?] & Node[x.N]`.
    pub fn wildcard_param_alias(&mut self, prefix: TypeId, p: SymbolId) -> Option<TypeId> {
        if self.wildcard_aliasing.contains(&(prefix, p)) {
            return None;
        }
        self.wildcard_aliasing.push((prefix, p));
        let alias = self.wildcard_param_alias_once(prefix, p);
        self.wildcard_aliasing.pop();
        alias
    }

    fn wildcard_param_alias_once(&mut self, prefix: TypeId, p: SymbolId) -> Option<TypeId> {
        let arg = self.arg_for_param(prefix, p)?;
        let (arg_lo, arg_hi) = self.bounds(arg)?;
        let info = self.info(p);
        let (lo, hi) = self.bounds(info)?;
        let class = self.symbol(p).owner?;
        let variance = self.symbol(p).variance();
        let builtins = self.defn();
        if variance > 0 && self.is_exactly(lo, builtins.nothing) {
            let hi = self.as_seen_from(hi, prefix, class);
            return Some(self.glb(arg_hi, hi));
        }
        if variance < 0 && self.is_exactly(hi, builtins.any) {
            let lo = self.as_seen_from(lo, prefix, class);
            return Some(self.lub(arg_lo, lo));
        }
        None
    }

    /// Determines the upper bound `prefix.p` has when the base type of `prefix` gives class type
    /// parameter `p` a wildcard: that of the wildcard met with that of `p` as seen from `prefix`
    /// (dotty's `argDenot`), as `Enum[x.E]` for `x.E` of `x: EnumSet[?]`.
    pub fn wildcard_param_upper(&mut self, prefix: TypeId, p: SymbolId) -> Option<TypeId> {
        let arg = self.arg_for_param(prefix, p)?;
        let (_, arg_hi) = self.bounds(arg)?;
        let info = self.info(p);
        let (_, hi) = self.bounds(info)?;
        let hi = self.as_seen_from(hi, prefix, self.symbol(p).owner?);
        Some(self.glb(arg_hi, hi))
    }
}
