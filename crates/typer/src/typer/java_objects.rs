// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Definitions.scala
//! `Object` parameters of Java members, which take values of any type (dotty's
//! `FromJavaObject`).

use super::Typer;
use tasty::{ANY, Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// `Any` for parameter type `p` of `method` if `p` is `java.lang.Object` and `method` a member
    /// of a Java class, `Any?` if it is `Object?`; `p` otherwise.
    pub fn from_java_object(&mut self, method: Option<SymbolId>, p: TypeId) -> TypeId {
        if let Type::Flexible(hi) = *self.u.ty(p) {
            let any = self.from_java_object(method, hi);
            return if any == hi { p } else { self.u.flexible(any) };
        }
        let object = self.u.defn().object;
        let dealiased = self.u.dealias(p);
        let is_object = matches!(self.u.ty(dealiased), Type::Sym(..) | Type::TypeRef(..))
            && self.u.class_symbol(dealiased) == Some(object);
        let java = method.is_some_and(|m| !self.u.is_entered_object_member(m) && self.is_java_member(m));
        if is_object && java { ANY } else { p }
    }

    /// `from_java_object` of `p`, the type a call of `method` gives its parameter `i`, the last if it
    /// has fewer; `p` if the parameter's declared type is a type parameter, as the `T` of
    /// `Arrays.asList[Object]("a")`.
    pub fn java_formal(&mut self, method: Option<SymbolId>, i: usize, p: TypeId) -> TypeId {
        let any = self.from_java_object(method, p);
        let generic = any != p && method.is_some_and(|m| self.declares_generic_param(m, i));
        if generic { p } else { any }
    }

    /// Whether parameter `i` of `method`, or the last if it has fewer, or its elements if repeated,
    /// are declared of a type parameter.
    fn declares_generic_param(&mut self, method: SymbolId, i: usize) -> bool {
        let info = self.u.info(method);
        let clause = self.u.param_clauses(info).into_iter().next();
        let Some(param) = clause.and_then(|(_, ps)| ps.get(i).or(ps.last()).copied()) else { return false };
        let mut param = self.repeated_param_elem(param).unwrap_or(param);
        while let Type::Flexible(hi) = *self.u.ty(param) {
            param = hi;
        }
        matches!(self.u.ty(param), Type::Param(..))
            || self.u.sym_of(param).is_some_and(|s| self.u.symbol(s).kind == Kind::TypeParam)
    }

    /// Reads bounds `bounds` of a type parameter of `method` as the class file's: `<: Object` of a
    /// Java member, as of the `T` of `Stream.of[T](values: T*)`, is `<: <FromJavaObject>`; other
    /// bounds are unchanged.
    pub fn java_param_bounds(&mut self, method: SymbolId, bounds: TypeId) -> TypeId {
        let Some((lo, hi)) = self.u.bounds(bounds) else { return bounds };
        if hi == ANY || self.from_java_object(Some(method), hi) != ANY {
            return bounds;
        }
        let from_java_object = self.u.intern_type(Type::Sym(None, self.u.defn().from_java_object));
        self.u.intern_type(Type::Bounds(lo, from_java_object))
    }

    /// `FromJavaObject` for element type `elem` of a repeated parameter of `method` that
    /// `from_java_object` makes `Any`, `elem` otherwise (dotty's element type of the arguments).
    pub fn java_object_elem(&mut self, method: Option<SymbolId>, elem: TypeId) -> TypeId {
        if elem == ANY || self.from_java_object(method, elem) != ANY {
            return elem;
        }
        let from_java_object = self.u.defn().from_java_object;
        self.u.intern_type(Type::Sym(None, from_java_object))
    }
}
