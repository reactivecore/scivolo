// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/GenericSignatures.scala
//! Value classes unboxed in signatures (dotty's `jsig` of a derived value class).

use super::{Boxing, Sig};
use crate::codegen::descriptors::primitive_box;
use tasty::{Erased, Kind, SymbolId, Type, TypeId};

impl Sig<'_> {
    /// Value class `c` of underlying value `value` referred to by `t`, as the value's type seen
    /// from `t`: a primitive standing for a type parameter as its box, an array as its erasure.
    pub fn value_class(&mut self, t: TypeId, c: SymbolId, value: SymbolId) {
        let underlying = self.u.info(value);
        let seen = self.u.as_seen_from(underlying, t, c);

        let declared_primitive = self.primitive(underlying).is_some();
        if !declared_primitive && let Some(e) = self.primitive(seen) {
            return match e {
                Erased::Unit => self.out.push_str("Lscala/runtime/BoxedUnit;"),
                e => self.class_sig(&primitive_box(&e).unwrap_or_default(), &[]),
            };
        }
        let array = self.u.class_symbol(underlying).is_some_and(|a| self.u.full_name(a) == "scala.Array");
        match array {
            true => {
                let e = self.u.erase(underlying);
                self.erased_sig(&e, Boxing::Unbox);
            }
            false => self.jsig(seen, false, Boxing::Unbox),
        }
    }

    /// Whether `t`, an opaque type as its right-hand side, derives from `AnyVal`.
    pub fn is_value(&mut self, t: TypeId) -> bool {
        let t = self.u.dealias_opaque(t);
        let any_val = self.u.defn().any_val;
        self.u.class_symbol(t).is_some_and(|c| any_val.is_some_and(|v| self.u.derives_from(c, v)))
    }

    /// The erasure of `t` if its class, also through a type parameter's bound or a constant's
    /// type, or the class of a union's join, is primitive (dotty's `isPrimitiveValueType`).
    fn primitive(&mut self, t: TypeId) -> Option<Erased> {
        let t = self.upper_bounded(t);
        let t = self.u.bounds(t).map_or(t, |(_, hi)| hi);
        if let Type::Or(a, b, _) = *self.u.ty(t) {
            return self.union_primitive(a, b);
        }
        if let Type::Sym(_, s) = *self.u.ty(t)
            && self.u.symbol(s).kind == Kind::TypeParam
            && let info = self.u.info(s)
            && let Some((_, hi)) = self.u.bounds(info)
        {
            return self.primitive(hi);
        }

        let t = self.u.widen(t);
        let c = self.u.class_symbol(t)?;
        let e = self.u.erase(t);
        (self.u.underlying(c).is_none() && matches!(e, Erased::Prim(_) | Erased::Unit)).then_some(e)
    }

    /// The primitive class of the join of `a | b`: a side's class past a `Nothing` side, else the
    /// class both sides share (dotty's `classSymbol` of an `OrType`).
    fn union_primitive(&mut self, a: TypeId, b: TypeId) -> Option<Erased> {
        if self.is_bottom(a) {
            return self.primitive(b);
        }
        if self.is_bottom(b) {
            return self.primitive(a);
        }

        let pa = self.primitive(a)?;
        (self.primitive(b)? == pa).then_some(pa)
    }

    /// Whether `t` has class `Nothing`: of a union both sides, of an intersection either (dotty's
    /// `hasClassSymbol(defn.NothingClass)`).
    fn is_bottom(&mut self, t: TypeId) -> bool {
        let t = self.upper_bounded(t);
        let t = self.u.dealias(t);
        match *self.u.ty(t) {
            Type::Or(a, b, _) => self.is_bottom(a) && self.is_bottom(b),
            Type::And(a, b) => self.is_bottom(a) || self.is_bottom(b),
            _ => self.u.class_symbol(t) == Some(self.u.defn().nothing),
        }
    }
}
