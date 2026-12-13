// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/classfile/ClassfileParser.scala
//! The wildcards of JDK members, which javalib and the JDK's declarations write `?`: bounded by
//! `<FromJavaObject>`, as dotty reads Java signatures.

use super::{ANY, Kind, SymbolId, Universe};
use crate::types::{Type, TypeId};

impl Universe {
    /// Type `t` of member `def` of a Java class of a `java.*` or `javax.*` package with the upper
    /// bound `Any` of its type arguments made `<FromJavaObject>`, but for those of arrays, which
    /// Java has no wildcards for. When javalib's sources are compiled, the upper bound `Any` of a
    /// type parameter of a JDK class javalib defines under another name too, as the JDK's class
    /// file declares it.
    pub fn with_java_wildcards(&mut self, def: SymbolId, t: TypeId) -> TypeId {
        let Some(owner) = self.symbol(def).owner else { return t };
        if !self.is_java_in_jdk_package(owner) {
            return t;
        }
        let class = self.full_name(owner);
        let from_java_object = self.intern_type(Type::Sym(None, self.defn().from_java_object));
        if let Type::Bounds(lo, hi) = *self.ty(t)
            && self.symbol(def).kind == Kind::TypeParam
            && self.javalib_sources()
            && super::jdk::defined_name(&class).is_some()
            && self.is_any(hi)
        {
            return self.intern_type(Type::Bounds(lo, from_java_object));
        }
        self.java_wildcards(t, from_java_object)
    }

    /// Returns upper bound `hi` of type parameter `p` as the JDK's class file declares it:
    /// `<FromJavaObject>` for `Any` if `p` is one of a Java class of a `java.*` or `javax.*`
    /// package, which javalib declares with the bound `Any`.
    pub fn java_param_upper(&mut self, p: SymbolId, hi: TypeId) -> TypeId {
        let Some(owner) = self.symbol(p).owner else { return hi };
        if !self.is_java_in_jdk_package(owner) || !self.is_any(hi) {
            return hi;
        }
        self.intern_type(Type::Sym(None, self.defn().from_java_object))
    }

    /// Tells whether class `c` is a Java class of a `java.*` or `javax.*` package.
    fn is_java_in_jdk_package(&self, c: SymbolId) -> bool {
        let class = self.full_name(c);
        (class.starts_with("java.") || class.starts_with("javax.")) && self.may_be_java(c)
    }

    fn java_wildcards(&mut self, t: TypeId, from_java_object: TypeId) -> TypeId {
        self.map_type(t, &mut |u, part| {
            let (tycon, args) = u.applied(part).map(|(c, a)| (c, a.to_vec()))?;
            if u.is_class_named(tycon, super::defn::ARRAY) {
                return None;
            }
            let args = args.into_iter().map(|a| {
                let ty = *u.ty(a);
                match ty {
                    Type::Bounds(lo, hi) if u.is_any(hi) => {
                        let lo = u.java_wildcards(lo, from_java_object);
                        u.intern_type(Type::Bounds(lo, from_java_object))
                    }
                    _ => u.java_wildcards(a, from_java_object),
                }
            });
            let args: Vec<_> = args.collect();
            Some(u.intern_applied(tycon, &args))
        })
    }

    /// Whether `t` refers to `scala.Any`, by no alias.
    pub fn is_any(&mut self, t: TypeId) -> bool {
        let any = self.defn().any;
        t == ANY || self.referenced(t) == Some(any)
    }
}
