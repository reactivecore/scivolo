// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//   compiler/src/dotty/tools/dotc/core/TypeUtils.scala
//! The type `NamedTuple.NamedTuple[Names, Values]` of named tuples: recognised, taken apart into
//! names and value types, and built.

use super::Typer;
use super::small_tuples::MAX_TUPLE_ARITY;
use tasty::defn::NAMED_TUPLE;
use tasty::{Type, TypeId};

/// How many elements a named tuple type may have.
const MAX_ELEMENTS: usize = 256;

impl Typer<'_> {
    /// Whether `t` widened is a named tuple, or an abstract type, intersection or union of them
    /// (dotty's `isNamedTupleType`).
    pub fn is_named_tuple_type(&mut self, t: TypeId) -> bool {
        let widened = self.u.widen(t);
        self.derived_named_tuple_args(widened).is_some()
    }

    /// The names and values types of named tuple `t`, of an abstract type its upper bound's, of an
    /// intersection those of the sides that have them, of a union those of both sides, of the same
    /// names, the values joined likewise (dotty's `defn.NamedTuple.unapply`).
    fn derived_named_tuple_args(&mut self, t: TypeId) -> Option<(TypeId, TypeId)> {
        if let Some(args) = self.named_tuple_args(t) {
            return Some(args);
        }
        match *self.u.ty(t) {
            Type::Or(a, b, soft) => {
                let (names, left) = self.derived_named_tuple_args(a)?;
                let (other, right) = self.derived_named_tuple_args(b)?;
                (other == names).then(|| (names, self.u.intern_type(Type::Or(left, right, soft))))
            }
            Type::And(a, b) => match (self.derived_named_tuple_args(a), self.derived_named_tuple_args(b)) {
                (Some((names, left)), Some((other, right))) => {
                    (names == other).then(|| (names, self.u.intern_type(Type::And(left, right))))
                }
                (left, right) => left.or(right),
            },
            _ => self.abstract_upper_bound(t).and_then(|hi| self.derived_named_tuple_args(hi)),
        }
    }

    /// The upper bound of abstract type `t`, applied or not, `None` if `t` is none or its own bound.
    fn abstract_upper_bound(&mut self, t: TypeId) -> Option<TypeId> {
        if self.u.applied(t).is_some() {
            return self.abstract_applied_upper(t).filter(|&hi| hi != t);
        }
        let (pre, s) = self.u.sym_ref(t)?;
        if !self.u.is_type_symbol(s) || self.u.symbol(s).kind == tasty::Kind::Class {
            return None;
        }
        self.complete(s);
        if let Some(hi) = self.u.opaque_upper(t) {
            return Some(hi);
        }
        let hi = match pre.and_then(|p| self.u.arg_for_param(p, s)) {
            Some(arg) => self.u.bounds(arg).map_or(arg, |(_, hi)| hi),
            None => crate::sealed::upper_bound(self.u, s),
        };
        (hi != t).then_some(hi)
    }

    /// The values tuple of `t` widened if it is a named tuple or an abstract type, intersection or
    /// union of them (dotty's `stripNamedTuple`).
    pub fn stripped_named_tuple(&mut self, t: TypeId) -> Option<TypeId> {
        let widened = self.u.widen(t);
        self.derived_named_tuple_args(widened).map(|(_, values)| values)
    }

    /// The values tuple of `t` widened if that is a named tuple, else `t`.
    pub fn strip_named_tuple(&mut self, t: TypeId) -> TypeId {
        self.stripped_named_tuple(t).unwrap_or(t)
    }

    /// The names and values type arguments of named tuple `t`.
    fn named_tuple_args(&mut self, t: TypeId) -> Option<(TypeId, TypeId)> {
        let nt = self.resolve_full_name(NAMED_TUPLE, true)?;
        let t = self.u.normalized(t);
        let t = self.u.dealias(t);
        let Some((tycon, &[names, values])) = self.u.applied(t) else { return None };
        (self.referenced(tycon) == Some(nt)).then_some((names, values))
    }

    /// The names and value types of named tuple `t` (dotty's `namedTupleElementTypes`).
    pub fn named_tuple_parts(&mut self, t: TypeId) -> Option<(Vec<String>, Vec<TypeId>)> {
        let (names, values) = self.named_tuple_args(t)?;
        let names = self.elements_of(names)?;
        let names: Option<Vec<String>> = names
            .iter()
            .map(|&n| {
                let n = self.u.dealias(n);
                match *self.u.ty(n) {
                    Type::Str(s) => Some(self.u.name(s).to_owned()),
                    _ => None,
                }
            })
            .collect();
        let values = self.elements_of(values)?;
        names.filter(|n| n.len() == values.len()).map(|n| (n, values))
    }

    /// `named_tuple_parts` of `t`, of an abstract type its upper bound's, of an intersection
    /// those of the sides that have them, of the same names, the values intersected, of a union
    /// those both sides have alike (dotty's
    /// `namedTupleElementTypes(derived = true)`).
    pub fn derived_named_tuple_parts(&mut self, t: TypeId) -> Option<(Vec<String>, Vec<TypeId>)> {
        if let Some(parts) = self.named_tuple_parts(t) {
            return Some(parts);
        }
        match *self.u.ty(t) {
            Type::Sym(..) | Type::Applied(..) => {
                let hi = self.abstract_upper_bound(t)?;
                self.derived_named_tuple_parts(hi)
            }
            Type::And(a, b) => match (self.derived_named_tuple_parts(a), self.derived_named_tuple_parts(b)) {
                (Some((names, left)), Some((other, right))) => (names == other).then(|| {
                    let values = left.iter().zip(&right).map(|(&l, &r)| self.u.intern_type(Type::And(l, r)));
                    (names, values.collect())
                }),
                (left, right) => left.or(right),
            },
            Type::Or(a, b, _) => {
                let left = self.derived_named_tuple_parts(a)?;
                (self.derived_named_tuple_parts(b)? == left).then_some(left)
            }
            _ => None,
        }
    }

    /// `NamedTuple.NamedTuple`, selected from the object `NamedTuple`.
    pub fn named_tuple_ref(&mut self) -> Option<TypeId> {
        let nt = self.resolve_full_name(NAMED_TUPLE, true)?;
        let module = self.u.symbol(nt).owner.and_then(|o| self.u.source_module(o))?;
        let prefix = crate::defn::type_ref(self.u, module);
        Some(self.u.intern_type(Type::Sym(Some(prefix), nt)))
    }

    /// `NamedTuple[(names…), (values…)]` with the names as string constant types.
    pub fn named_tuple_type(&mut self, names: &[String], values: &[TypeId]) -> Option<TypeId> {
        let nt = self.named_tuple_ref()?;
        let names: Vec<TypeId> = names.iter().map(|n| self.u.str_type(n)).collect();
        let names = self.values_type(&names)?;
        let values = self.values_type(values)?;
        Some(self.u.intern_applied(nt, &[names, values]))
    }

    /// The tuple type of `elems`: `TupleN[elems…]`, above 22 elements their `*:` chain.
    pub fn values_type(&mut self, elems: &[TypeId]) -> Option<TypeId> {
        if elems.is_empty() || elems.len() > MAX_TUPLE_ARITY {
            return self.nested_pairs(elems).ok();
        }
        let class = self.resolve_full_name(&format!("scala.Tuple{}", elems.len()), true)?;
        let class = crate::defn::type_ref(self.u, class);
        Some(self.u.intern_applied(class, elems))
    }

    /// The element types of tuple type `t`: a `TupleN` or a `*:` chain, normalized at each step.
    pub fn elements_of(&mut self, t: TypeId) -> Option<Vec<TypeId>> {
        let pair = self.resolve_full_name("scala.*:", true)?;
        let (mut elems, mut t) = (Vec::new(), t);
        for _ in 0..MAX_ELEMENTS {
            t = self.u.normalized(t);
            let d = self.u.dealias(t);
            t = self.u.normalized(d);
            let Some((c, args)) = self.u.applied(t) else { break };
            let args = args.to_vec();
            let class = self.u.class_symbol(c);
            if class.is_some_and(|c| self.u.full_name(c) == format!("{}{}", crate::defn::TUPLE, args.len())) {
                elems.extend(args);
                return Some(elems);
            }
            let [head, tail] = args[..] else { break };
            if class != Some(pair) {
                break;
            }
            elems.push(head);
            t = tail;
        }
        let rest = self.tuple_elements(t)?;
        elems.extend(rest);
        Some(elems)
    }
}
