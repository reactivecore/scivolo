//! The type arguments of an implicit's type that no instantiation fits to those of a searched type.

use super::Typer;
use tasty::{Kind, SymbolId, Type, TypeId, TypeVars, Universe};

/// The classes a type argument may conform to or from without deriving: the top and bottom
/// classes, and the universal traits of value classes.
const UNRELATABLE: &[&str] = &[
    "scala.Any",
    "scala.AnyVal",
    "scala.Matchable",
    "scala.Nothing",
    "scala.Null",
    "java.lang.Object",
    "scala.Singleton",
];

impl Typer<'_> {
    /// Whether `t`, the result of implicit `s`, and `formal`, both seen as class `c`, have type
    /// arguments at one position that no instantiation of `t` relates: classes neither of which
    /// derives from the other, as `Ord[List[T]]` and `Ord[Foo]`; an abstract type of an object and
    /// another type (`abstract_type_differs`); a type without type parameters
    /// of `s` outside the bounds of an open type variable (`outside_var_bounds`); or, if `bounds`,
    /// at a position not covariant, a type parameter of `s` (or one applied) whose upper bound is
    /// of a class that the class of `formal`'s argument does not derive from, as `W[M[K, V]]` with
    /// `M[A, B] <: Map[A, B]` and `W[Int]`.
    pub fn unrelated_class_args(
        &mut self,
        t: TypeId,
        (c, s): (SymbolId, SymbolId),
        formal: TypeId,
        bounds: bool,
    ) -> bool {
        let (Some(a), Some(b)) = (self.u.base_type(t, c), self.u.base_type(formal, c)) else { return false };
        let (Some((_, a)), Some((_, b))) = (
            self.u.applied(a).map(|(x, y)| (x, y.to_vec())),
            self.u.applied(b).map(|(x, y)| (x, y.to_vec())),
        ) else {
            return false;
        };
        let variances = self.u.variances(c);
        let ordinary = |u: &mut Universe, k: SymbolId| !UNRELATABLE.contains(&u.full_name(k).as_str());
        a.into_iter().zip(b).enumerate().any(|(i, (x, y))| {
            let x = self.u.dealias(x);
            let y = self.u.dealias(y);
            let variance = variances.get(i).copied();
            if self.outside_var_bounds((x, y), variance, s) {
                return true;
            }
            if variance == Some(0) && self.abstract_type_differs(x, y) {
                return true;
            }
            let Some(cy) = self.types().direct_class(y).filter(|&k| ordinary(self.u, k)) else {
                return false;
            };
            if let Some(cx) = self.types().direct_class(x) {
                return ordinary(self.u, cx) && !self.u.derives_from(cx, cy) && !self.u.derives_from(cy, cx);
            }
            let bound = self.bound_class(x, s).filter(|&k| bounds && ordinary(self.u, k));
            matches!(variance, Some(0 | -1)) && bound.is_some_and(|k| !self.u.derives_from(cy, k))
        })
    }

    /// Whether one of `x` and `y` is an abstract type of an object without a lower bound, applied
    /// or not, and the other a class type or another such type: never equal, as `O.T[K]` of
    /// `object O { type T[K] }` and `Int`.
    fn abstract_type_differs(&mut self, x: TypeId, y: TypeId) -> bool {
        let is_class = |t: &mut Self, k: TypeId| {
            let c = t.types().direct_class(k);
            c.is_some_and(|c| !UNRELATABLE.contains(&t.u.full_name(c).as_str()))
        };
        match (self.object_abstract_type(x), self.object_abstract_type(y)) {
            (Some(a), Some(b)) => a != b,
            (Some(_), None) => is_class(self, y),
            (None, Some(_)) => is_class(self, x),
            (None, None) => false,
        }
    }

    /// The abstract type of an object, not opaque and without a lower bound, that `t` refers to or
    /// applies; also one the object inherits, as `O.Type` of `object O extends Newtype`. `None` for
    /// a type that more than one class of the object declares, whose bounds dotty intersects.
    fn object_abstract_type(&mut self, t: TypeId) -> Option<SymbolId> {
        let tycon = self.u.applied(t).map_or(t, |(tycon, _)| tycon);
        let (prefix, s) = match *self.u.ty(tycon) {
            Type::Sym(p, s) => (p, s),
            Type::TypeRef(p, _) => (Some(p), self.u.resolve_ref(tycon)?),
            _ => return None,
        };
        let sym = self.u.symbol(s);
        if sym.kind != Kind::Type || sym.is_opaque() {
            return None;
        }
        let (name, owner) = (sym.name.clone(), sym.owner);
        let class = match owner.filter(|&o| self.u.is_module_class(o)) {
            Some(o) => o,
            None => self.prefix_object_class(prefix?)?,
        };
        let declaring = self.u.linearization(class).into_iter().filter(|&c| {
            let decls = self.u.symbol(c).decls.clone();
            decls.iter().any(|&d| self.u.symbol(d).kind == Kind::Type && self.u.symbol(d).name == name)
        });
        if declaring.count() != 1 {
            return None;
        }
        let info = self.u.info(s);
        let info = self.u.lambda_bounds(info);
        let (lo, _) = self.u.bounds(info)?;
        self.u.is_nothing_bound(lo).then_some(s)
    }

    /// Determines the class of the object prefix `p` refers to, as that of `O` for `O.T`.
    pub fn prefix_object_class(&mut self, p: TypeId) -> Option<SymbolId> {
        let o = self.u.sym_of(p).or_else(|| self.u.resolve_ref(p))?;
        match self.u.is_module_class(o) {
            true => Some(o),
            false => self.u.is_module(o).then(|| self.u.module_class(o)).flatten(),
        }
    }

    /// Whether `x`, a type argument of implicit `s` without type parameters or variables, lies
    /// outside the fully defined bounds of `y`, an open type variable, at a position of variance
    /// `variance`: `Shown` for `P <: Product` at the covariant result of `Conversion[A, Shown]`.
    fn outside_var_bounds(&mut self, (x, y): (TypeId, TypeId), variance: Option<i8>, s: SymbolId) -> bool {
        let (Some(v), Some(variance)) = (self.u.var(y), variance) else { return false };
        let (lo, hi) = self.constraint.bounds(v);
        let own = |u: &Universe, p: TypeId| match *u.ty(p) {
            Type::Sym(None, q) => u.symbol(q).owner == Some(s),
            _ => u.param_ref(p).is_some() || u.var(p).is_some(),
        };
        if [x, lo, hi].into_iter().any(|t| self.u.any_part(t, &mut |u, p| own(u, p))) {
            return false;
        }
        variance >= 0 && !self.u.is_subtype(x, hi) || variance <= 0 && !self.u.is_subtype(lo, x)
    }

    /// The class of the upper bound of `x`, a type parameter of polymorphic implicit `s` or one
    /// applied, as `Map` for `M[K, V]` of `[K, V, M[A, B] <: Map[A, B]]`: a parameter of its
    /// polymorphic type, or the symbol of one of its type parameters, as read from TASTy.
    fn bound_class(&mut self, x: TypeId, s: SymbolId) -> Option<SymbolId> {
        let tycon = self.u.applied(x).map_or(x, |(tycon, _)| tycon);
        let info = self.u.info(s);
        let bounds = match (*self.u.ty(tycon), *self.u.ty(info)) {
            (Type::Sym(None, p), _) if self.u.symbol(p).owner == Some(s) => self.u.info(p),
            (_, Type::Poly { binder, params, .. }) => {
                let (_, i) = self.u.param_ref(tycon).filter(|&(b, _)| b == binder)?;
                self.u.params_of(params).get(i as usize)?.1
            }
            _ => return None,
        };
        let upper = |u: &Universe, t: TypeId| u.bounds(t).map_or(t, |(_, hi)| hi);
        let hi = upper(self.u, bounds);
        let hi = self.u.lambda(hi).map_or(hi, |l| l.result);
        let hi = upper(self.u, hi);
        let hi = self.u.dealias(hi);
        self.types().direct_class(hi)
    }
}
