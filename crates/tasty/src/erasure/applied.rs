// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Erasure of applied types: arrays (dotty's `isGenericArrayElement`), tuples, unions and
//! intersections written as `|[A, B]`/`&[A, B]`, and applied aliases.

use super::special::tuple;
use super::{Erased, object};
use crate::symbols::Budgets;
use crate::types::{Type, TypeId};
use crate::{Kind, Universe};
use names::tpnme;

/// The refusal of a type whose erasure is an array of itself.
pub const ARRAY_OF_ITSELF: &str = "type bounded by an array of itself";

impl Universe {
    pub fn erase_applied(&mut self, tycon: TypeId, args: &[TypeId]) -> Erased {
        match self.class_name(tycon).as_deref() {
            Some("scala.Array") => match args.first() {
                Some(&elem) => self.erase_array(elem),
                None => object(),
            },
            Some("scala.*:") => match args {
                [_, tail] => match self.tuple_arity(*tail) {
                    Some(n) => tuple(n + 1),
                    None => Erased::Class("scala.Product".into()),
                },
                _ => Erased::Class("scala.Product".into()),
            },
            Some("scala.|") if args.len() == 2 => self.erase_or(args[0], args[1]),
            Some("scala.&") if args.len() == 2 => self.erase_and(args[0], args[1]),
            Some(_) => match self.generic_underlying(tycon, args) {
                Some(arg) => super::special::boxed(self.erase_boxed(arg)).boxing_unit(),
                None => self.erase(tycon),
            },
            None => match self.expand(tycon, args).or_else(|| self.expand_opaque(tycon, args)) {
                Some(t)
                    if self
                        .referenced(tycon)
                        .is_some_and(|s| self.symbol(s).flags.has(crate::tags::OPAQUE)) =>
                {
                    let t = self.without_array_wildcard(t);
                    self.erase(t)
                }
                Some(t) => self.erase(t),
                None if let Some(alias) = self.overriding_member(tycon) => {
                    let applied = self.intern_applied(alias, args);
                    let reduced = self.dealias_step(applied);
                    self.erase(reduced)
                }
                None => match self.expand_upper(tycon, args) {
                    Some(t) if !self.any_part(t, &mut |_, x| x == tycon) => self.erase(t),
                    _ => self.erase(tycon),
                },
            },
        }
    }

    /// `Array[Unit]` for `t = Array[? <: Unit]`, else `t`: the right-hand side of an opaque type
    /// erases as dotty's `IArray[Unit]` to `BoxedUnit[]`.
    fn without_array_wildcard(&mut self, t: TypeId) -> TypeId {
        let Some((tycon, &[arg])) = self.applied(t) else { return t };
        if self.class_name(tycon).as_deref() != Some("scala.Array") {
            return t;
        }
        let Type::Bounds(_, hi) = *self.ty(arg) else { return t };
        match self.class_name(hi).as_deref() {
            Some("scala.Unit") => self.intern_applied(tycon, &[hi]),
            _ => t,
        }
    }

    /// The argument of `tycon[args]`, a value class whose underlying value has the type of one of
    /// its type parameters, for that parameter (dotty's `eraseDerivedValueClass`).
    fn generic_underlying(&mut self, tycon: TypeId, args: &[TypeId]) -> Option<TypeId> {
        let class = self.class_symbol(tycon)?;
        let value = self.underlying(class)?;
        let info = self.info(value);
        let param = self.referenced(info).filter(|&p| self.symbol(p).kind == Kind::TypeParam)?;
        let i = self.type_params(class).iter().position(|&p| p == param)?;
        args.get(i).copied()
    }

    /// `Array[elem]`: `Object` for a generic element or a wildcard bounded by `Unit`, else an
    /// array of the erased element (`BoxedUnit` for `Unit`, in Scala 2 `Object` for `Nothing` and
    /// `Null`). An array nested deeper than any array of the JVM, as `T <: Array[T]` is, erases to
    /// `Object` and sets `erasure_exhausted`.
    fn erase_array(&mut self, elem: TypeId) -> Erased {
        let wildcard = self.bounds(elem).is_some();
        if self.is_generic(elem) {
            return object();
        }
        if self.budgets.erasure_exhausted || self.budgets.erased_array_depth == Budgets::MAX_ARRAY_DIMENSIONS
        {
            self.budgets.erasure_exhausted = true;
            return object();
        }
        self.budgets.erased_array_depth += 1;
        let erased = self.erase_boxed(elem);
        self.budgets.erased_array_depth -= 1;
        Erased::Array(Box::new(match erased {
            Erased::Unit if wildcard => return object(),
            Erased::Unit => Erased::boxed_unit(),
            Erased::Nothing | Erased::Null if self.scala2_erasure() => object(),
            e => e,
        }))
    }

    /// The number of elements of tuple type `t` if it is known: a `*:` chain ending in the type of
    /// object `EmptyTuple`, not its alias, or a `TupleN`, or a match type that reduces to one
    /// (dotty's `tupleArity`).
    fn tuple_arity(&mut self, t: TypeId) -> Option<usize> {
        let ty = *self.ty(t);
        let module = match ty {
            Type::Applied(c, a)
                if self.class_name(c).as_deref() == Some("scala.*:") && self.types_of(a).len() == 2 =>
            {
                return Some(1 + self.tuple_arity(self.types_of(a)[1])?);
            }
            Type::And(a, b) | Type::Or(a, b, _) => {
                let n = self.tuple_arity(a)?;
                return (self.tuple_arity(b)? == n).then_some(n);
            }
            Type::Sym(_, s) => Some(s),
            Type::TermRef(p, n) => self.resolve(p, n, false),
            _ => None,
        };
        if let Some(r) = self.try_normalize(t) {
            return self.tuple_arity(r);
        }
        if let Some(s) = module.filter(|&s| self.is_module(s)) {
            let empty = self.symbol(s).name == tpnme::EMPTY_TUPLE && self.full_name(s).starts_with("scala.");
            return empty.then_some(0);
        }
        let d = self.dealias(t);
        let (c, n) = self.applied(d).map(|(c, args)| (c, args.len()))?;
        (self.class_name(c) == Some(format!("scala.Tuple{n}"))).then_some(n)
    }

    /// Finds the prefix and the symbol of reference `t`, by symbol as `sym_ref` or by name, as TASTy
    /// refers to the members of a prefix.
    pub fn path_ref(&mut self, t: TypeId) -> Option<(Option<TypeId>, crate::SymbolId)> {
        match *self.ty(t) {
            Type::Sym(p, s) => Some((p, s)),
            Type::TypeRef(p, _) | Type::TermRef(p, _) => self.resolve_ref(t).map(|s| (Some(p), s)),
            _ => None,
        }
    }

    /// The symbol a `Sym` or `TypeRef` refers to.
    pub fn referenced(&mut self, t: TypeId) -> Option<crate::SymbolId> {
        match *self.ty(t) {
            Type::Sym(_, s) => Some(s),
            Type::TypeRef(p, n) => self.resolve(p, n, true),
            _ => None,
        }
    }
}
