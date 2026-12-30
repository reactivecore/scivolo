// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErasure.scala
//! Erasure of unions (dotty's `erasedLub`).

use super::{Erased, object};
use crate::tags::TRAIT;
use crate::types::{Type, TypeId};
use crate::{SymbolId, Universe};
use rustc_hash::FxHashMap;

impl Universe {
    /// The erasure of `a | b`: the other side for `Nothing`; `Object` beside a value class; the
    /// other side for `Null` beside a reference, `BoxedUnit` beside `Unit`; one side if both erase
    /// alike; an array of the joined elements; the closest common base class of the erased sides;
    /// else `Object`.
    pub fn erase_or(&mut self, a: TypeId, b: TypeId) -> Erased {
        UnionErasure::default().erase_or(self, a, b)
    }
}

/// The erasure of one union, each of its nested unions and their classes computed once.
#[derive(Default)]
struct UnionErasure {
    erased: FxHashMap<TypeId, Erased>,
    classes: FxHashMap<(TypeId, String), Option<SymbolId>>,
}

impl UnionErasure {
    fn erase_or(&mut self, u: &mut Universe, a: TypeId, b: TypeId) -> Erased {
        let (ea, eb) = (self.erase(u, a), self.erase(u, b));
        let null_stripped = |e: &Erased, null: &Erased| {
            *null == Erased::Null && matches!(e, Erased::Class(_) | Erased::Array(_))
        };
        if u.pseudo_unions() && !null_stripped(&ea, &eb) && !null_stripped(&eb, &ea) {
            return Erased::Class(crate::defn::PSEUDO_UNION_CLASS.into());
        }
        let boxed_unit = Erased::boxed_unit();
        let unit_or = |x: &Erased, y: &Erased| *x == Erased::Unit && (*y == Erased::Null || *y == boxed_unit);
        if unit_or(&ea, &eb) || unit_or(&eb, &ea) {
            return boxed_unit;
        }
        let nothing = ea == Erased::Nothing || eb == Erased::Nothing;
        if !nothing && (u.is_value_class(a) || u.is_value_class(b)) {
            return object();
        }
        if let (Erased::Class(na), Erased::Class(nb)) = (&ea, &eb)
            && ea != eb
        {
            let (ca, cb) = (self.lub_class(u, a, na), self.lub_class(u, b, nb));
            return u.erased_common_base(ca, cb);
        }
        u.erased_lub(ea, eb)
    }

    /// Erases `t` as `Universe::erase` does, a union once.
    fn erase(&mut self, u: &mut Universe, t: TypeId) -> Erased {
        let Type::Or(a, b, _) = *u.ty(t) else { return u.erase(t) };
        if let Some(e) = self.erased.get(&t) {
            return e.clone();
        }
        let e = self.erase_or(u, a, b);
        self.erased.insert(t, e.clone());
        e
    }

    /// The class of side `t` of a union, seen through opaque types, erased to class `name`: of the side `glb_side` picks of an
    /// intersection, the common base of the sides of a union without a class, else the class
    /// named `name`.
    fn lub_class(&mut self, u: &mut Universe, t: TypeId, name: &str) -> Option<SymbolId> {
        let key = (t, name.to_owned());
        if let Some(&c) = self.classes.get(&key) {
            return c;
        }
        let c = self.lub_class_once(u, t, name);
        self.classes.insert(key, c);
        c
    }

    fn lub_class_once(&mut self, u: &mut Universe, t: TypeId, name: &str) -> Option<SymbolId> {
        let mut widened = u.widen(t);
        widened = u.dealias_opaque(widened);
        while let Type::And(x, y) = *u.ty(widened) {
            let picked = u.glb_side(x, y);
            widened = u.dealias_opaque(picked);
        }
        let erases_to = |u: &mut Universe, c: SymbolId, name: &str| {
            let t = u.intern_type(Type::Sym(None, c));
            matches!(u.erase(t), Erased::Class(n) if n == name)
        };
        let mut side = |u: &mut Universe, s: TypeId| match self.erase(u, s) {
            Erased::Class(n) => self.lub_class(u, s, &n).filter(|&c| erases_to(u, c, &n)),
            _ => None,
        };
        let found = match (u.erased_class(widened), *u.ty(widened)) {
            (None, Type::Or(x, y, _)) => match (side(u, x), side(u, y)) {
                (Some(cx), Some(cy)) => u.common_base(cx, cy),
                (cx, cy) => cx.or(cy),
            },
            (found, _) => found,
        };
        found.filter(|&c| erases_to(u, c, name)).or_else(|| {
            let r = u.class_ref(name);
            u.class_symbol(r)
        })
    }
}

impl Universe {
    /// Determines the class dotty's `erasedLub` joins classes `a` and `b` to, value classes kept;
    /// `None` for `Object`.
    pub fn erased_lub_class(&mut self, a: SymbolId, b: SymbolId) -> Option<SymbolId> {
        self.common_base(a, b)
    }

    /// The erasure of the `common_base` of `a` and `b`, else `Object`.
    fn erased_common_base(&mut self, a: Option<SymbolId>, b: Option<SymbolId>) -> Erased {
        match a.zip(b).and_then(|(a, b)| self.common_base(a, b)) {
            Some(base) => {
                let base = self.intern_type(Type::Sym(None, base));
                self.erase(base)
            }
            None => object(),
        }
    }

    /// dotty's `erasedLub` of erased types `a` and `b`.
    fn erased_lub(&mut self, a: Erased, b: Erased) -> Erased {
        match (a, b) {
            (Erased::Nothing, x) | (x, Erased::Nothing) => x,
            (Erased::Null, x) | (x, Erased::Null) if is_reference(&x) => x,
            (x, y) if x == y => x,
            (Erased::Array(x), Erased::Array(y)) => match (*x, *y) {
                (x, y) if x.is_primitive() || y.is_primitive() => object(),
                (x, y) => Erased::Array(Box::new(self.erased_lub(x, y))),
            },
            (Erased::Class(x), Erased::Class(y)) => {
                let [x, y] = [x, y].map(|n| self.class_of_binary_name(&n));
                self.erased_common_base(x, y)
            }
            _ => object(),
        }
    }

    /// The common base of `a` and `b` in dotty's `erasedLub`: of the bases of `a` but `Pure` that
    /// `b` derives from, up to and including the first trait, the last one no other of them
    /// derives from.
    fn common_base(&mut self, a: SymbolId, b: SymbolId) -> Option<SymbolId> {
        let mut candidates = Vec::new();
        for base in self.linearization(a) {
            if self.full_name(base) != "scala.caps.Pure" && self.derives_from(b, base) {
                candidates.push(base);
                if self.symbol(base).flags.has(TRAIT) {
                    break;
                }
            }
        }
        let minimal = |u: &mut Self, c: SymbolId| {
            u.full_name(c) != "scala.*:" && candidates.iter().all(|&x| x == c || !u.derives_from(x, c))
        };
        let base = candidates.iter().copied().rfind(|&c| minimal(self, c))?;
        let full = self.full_name(base);
        (!matches!(full.as_str(), "scala.Any" | "scala.AnyVal")).then_some(base)
    }
}

fn is_reference(e: &Erased) -> bool {
    matches!(e, Erased::Class(_) | Erased::Array(_) | Erased::Null | Erased::Nothing)
}

#[cfg(test)]
mod tests {
    use super::{Erased, object};
    use crate::defn::PrimitiveClass;

    #[test]
    fn erased_lub_of_bottoms_and_arrays() {
        let mut u = crate::Universe::empty();
        let mut lub = |a, b| u.erased_lub(a, b);
        let array = |e: Erased| Erased::Array(Box::new(e));
        let string = Erased::string;
        let int = || Erased::Prim(&PrimitiveClass::INT);
        let long = || Erased::Prim(&PrimitiveClass::LONG);
        let cases = [
            (Erased::Nothing, int(), int()),
            (Erased::Null, string(), string()),
            (Erased::Null, int(), object()),
            (Erased::Null, array(int()), array(int())),
            (int(), int(), int()),
            (int(), long(), object()),
            (array(int()), array(int()), array(int())),
            (array(int()), array(long()), object()),
            (array(int()), array(string()), object()),
            (array(array(string())), array(array(string())), array(array(string()))),
            (array(string()), string(), object()),
        ];
        for (a, b, expected) in cases {
            assert_eq!(lub(a.clone(), b.clone()), expected, "{a:?} | {b:?}");
            assert_eq!(lub(b.clone(), a.clone()), expected, "{b:?} | {a:?}");
        }
    }
}
