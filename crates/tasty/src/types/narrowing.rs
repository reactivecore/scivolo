// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//! Term refinements that narrow the member they refine.

use super::{Type, TypeId};
use crate::{SymbolId, Universe};

impl Universe {
    /// Determines the info a refinement of `prefix`'s widened type, or of its upper bound if that
    /// type is abstract, gives term member `m` of type `info`: the refinement's if it narrows
    /// `info` with the same parameters, else their intersection, as `=> Int & String` of
    /// `Box { def num: String }` with `def num: Int` in `Box` (dotty's `infoMeet` of the refined
    /// member); `(): Int` of `def w(): Int` with `def w: Any`; `None` without a refinement, where
    /// the parameters differ, or where a `()` refinement does not conform to a member without.
    pub fn narrowing_refinement(&mut self, prefix: TypeId, m: SymbolId, info: TypeId) -> Option<TypeId> {
        let name = self.interned_name(m);
        let refined = self.refinement_or_bound_named(prefix, name).filter(|&r| r != info)?;
        let (narrows, refined) = match (*self.ty(refined), *self.ty(info)) {
            (Type::Method { .. }, Type::Method { .. }) => (self.method_narrows(refined, info), refined),
            (
                Type::Poly { binder, params: p, result: r },
                Type::Poly { binder: b2, params: q, result: s },
            ) if self.params_of(p).len() == self.params_of(q).len() => {
                let own = self.type_params(m);
                let ours = |u: &mut Self, t| {
                    u.map_type(t, &mut |u, t| {
                        let i = match *u.ty(t) {
                            Type::Param(b, i) if b == b2 => i,
                            Type::Sym(None, x) => own.iter().position(|&o| o == x)? as u32,
                            _ => return None,
                        };
                        Some(u.intern_type(Type::Param(binder, i)))
                    })
                };
                let s = ours(self, s);
                let n = self.params_of(q).len();
                let bounds: Vec<TypeId> = (0..n)
                    .map(|i| {
                        let b = self.params_of(q)[i].1;
                        ours(self, b)
                    })
                    .collect();
                let same_bounds = (0..n).all(|i| self.same_bounds(self.params_of(p)[i].1, bounds[i]));
                (same_bounds && self.method_narrows(r, s), refined)
            }
            (Type::ByName(r), Type::ByName(s)) => (self.is_subtype(r, s), refined),
            (Type::Method { result, .. }, _) if self.nullary_of_value(refined, info) => {
                return self.nullary_conforms(result, m, info).then_some(refined);
            }
            (Type::Method { .. } | Type::Poly { .. }, _) => return None,
            (_, Type::Method { .. } | Type::Poly { .. } | Type::ByName(_)) => return None,
            (Type::ByName(r), _) => (self.is_subtype(r, info), r),
            _ => (self.is_subtype(refined, info), refined),
        };
        if narrows { Some(refined) } else { self.info_meet(info, refined) }
    }

    /// Whether method type `a` has the parameter types of `b` and a result conforming to its, or
    /// value type `a` (a polymorphic method's result without value parameters) conforms to `b`.
    fn method_narrows(&mut self, a: TypeId, b: TypeId) -> bool {
        let method = |u: &Self, t| matches!(u.ty(t), Type::Method { .. });
        if !method(self, a) && !method(self, b) {
            return self.is_subtype(a, b);
        }
        let (Type::Method { params: p, result: r, .. }, Type::Method { params: q, result: s, .. }) =
            (*self.ty(a), *self.ty(b))
        else {
            return false;
        };
        let n = self.params_of(p).len();
        n == self.params_of(q).len()
            && (0..n).all(|i| {
                let (x, y) = self.repeated_elems_of_both(self.params_of(p)[i].1, self.params_of(q)[i].1);
                self.is_same(x, y)
            })
            && self.is_subtype(r, s)
    }

    /// Whether refinement info `refined` is no method and Scala member info `info` a method with
    /// only empty parameter lists, as `def z: Int` of `def z(): Any`: the two match (dotty's
    /// `MethodNotAMethodMatch`), and the refinement leaves the member as it is.
    pub fn leaves_nullary_method(&mut self, refined: TypeId, info: TypeId) -> bool {
        if matches!(self.ty(refined), Type::Method { .. } | Type::Poly { .. }) {
            return false;
        }
        let mut t = info;
        let mut method = false;
        loop {
            match *self.ty(t) {
                Type::Method { params, result, .. } if self.params_of(params).is_empty() => {
                    (method, t) = (true, result);
                }
                Type::Method { .. } | Type::Poly { .. } => return false,
                _ => return method,
            }
        }
    }

    /// Whether refinement info `refined` is a method with one empty parameter list and a value
    /// result, and Scala member info `info` no method, as `def w(): Int` of `def w: Any`: the two
    /// match (dotty's `MethodNotAMethodMatch`).
    pub fn nullary_of_value(&mut self, refined: TypeId, info: TypeId) -> bool {
        let Type::Method { params, result, implicit: false, .. } = *self.ty(refined) else {
            return false;
        };
        let methodic = |u: &Self, t| matches!(u.ty(t), Type::Method { .. } | Type::Poly { .. });
        self.params_of(params).is_empty() && !methodic(self, result) && !methodic(self, info)
    }

    /// Whether `(): result` conforms to info `info` of member `m`, no method, as dotty's
    /// `()T <: => T` of a `def` without parameter lists and `()T <: Any` of a `val` decide: then
    /// the refinement gives the member its type, else the member keeps its own (dotty's
    /// `goRefined` with `rinfo <:< joint.info`).
    fn nullary_conforms(&mut self, result: TypeId, m: SymbolId, info: TypeId) -> bool {
        match *self.ty(info) {
            Type::ByName(t) => self.is_subtype(result, t),
            _ if self.symbol(m).kind == crate::Kind::Def => self.is_subtype(result, info),
            _ => {
                let info = self.dealias(info);
                self.is_any(info)
            }
        }
    }

    /// Whether type parameter bounds `a` and `b` are the same.
    fn same_bounds(&mut self, a: TypeId, b: TypeId) -> bool {
        match (*self.ty(a), *self.ty(b)) {
            (Type::Bounds(l1, h1), Type::Bounds(l2, h2)) => self.is_same(l1, l2) && self.is_same(h1, h2),
            _ => self.is_same(a, b),
        }
    }

    fn is_same(&mut self, x: TypeId, y: TypeId) -> bool {
        x == y || self.is_subtype(x, y) && self.is_subtype(y, x)
    }
}
