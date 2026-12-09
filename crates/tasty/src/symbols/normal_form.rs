// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The normal form in which member types are matched.

use super::{Kind, SymbolId, Universe};
use crate::types::{Type, TypeId, TypeList};

/// How many aliases `normalize` expands along one path.
const MAX_ALIASES: u32 = 64;

impl Universe {
    /// `t` with references resolved to their symbols, prefixes of classes and type parameters
    /// dropped, aliases (an abstract type's in its prefix, but `<FromJavaObject>`) and applied type
    /// lambdas expanded and reduced, annotations removed and `ImpureX` read as `X`. An alias member,
    /// also one overriding an abstract type in its prefix, is seen from the prefix; an abstract
    /// type its prefix overrides by an opaque or abstract one refers to that member. An
    /// application of an alias inside that alias's own expansion stays as it is, as the
    /// `Append[xs, Y]` in the cases of `Tuple.Append[X, Y]`.
    pub fn normalize(&mut self, t: TypeId) -> TypeId {
        self.normalize_within(t, MAX_ALIASES, &mut Vec::new())
    }

    fn normalize_within(&mut self, t: TypeId, depth: u32, expanding: &mut Vec<SymbolId>) -> TypeId {
        let Some(depth) = depth.checked_sub(1) else { return t };
        self.map_type(t, &mut |u, x| match *u.ty(x) {
            Type::Annotated(inner, _) => Some(u.normalize_within(inner, depth, expanding)),
            Type::Applied(tycon, args) => u.normalize_applied(tycon, args, depth, expanding),
            Type::Sym(_, _) | Type::TypeRef(_, _) => u.normalize_ref(x, depth, expanding),
            _ => None,
        })
    }

    /// The normal form of `tycon[args]`, its arguments normalized before they are substituted;
    /// none for an application of an alias in `expanding`.
    fn normalize_applied(
        &mut self,
        tycon: TypeId,
        args: TypeList,
        depth: u32,
        expanding: &mut Vec<SymbolId>,
    ) -> Option<TypeId> {
        let alias = match *self.ty(tycon) {
            Type::Sym(_, s) => Some(s),
            Type::TypeRef(p, n) => self.resolve(p, n, true),
            _ => None,
        }
        .filter(|&s| self.symbol(s).kind == Kind::Type);
        if alias.is_some_and(|s| expanding.contains(&s)) {
            return None;
        }

        let args: Vec<TypeId> = self.types_of(args).to_vec();
        let args: Vec<TypeId> =
            args.into_iter().map(|a| self.normalize_within(a, depth, expanding)).collect();
        let expanded = match self.lambda(tycon).map(|l| (l.binder, l.names(), l.result)) {
            Some((binder, names, result)) => self.subst(result, binder, &names, &args),
            _ => match self.expand(tycon, &args).filter(|&e| self.bounds(e).is_none()) {
                Some(e) => e,
                None => {
                    let member = match *self.ty(tycon) {
                        Type::Sym(Some(prefix), s) => {
                            let name = self.interned_name(s);
                            self.resolve(prefix, name, true).filter(|&m| m != s).map(|m| (prefix, m))
                        }
                        _ => None,
                    };
                    let Some((prefix, member)) = member else {
                        let tycon = self.normalize_within(tycon, depth, expanding);
                        return Some(self.intern_applied(tycon, &args));
                    };
                    let tycon = self.intern_type(Type::Sym(Some(prefix), member));
                    self.expand(tycon, &args).unwrap_or_else(|| self.intern_applied(tycon, &args))
                }
            },
        };

        let expanded = self.normalized(expanded);
        expanding.extend(alias);
        let normal = self.normalize_within(expanded, depth, expanding);
        expanding.truncate(expanding.len() - usize::from(alias.is_some()));
        Some(normal)
    }

    /// The normal form of reference `x` to a class, type parameter or type member; none for
    /// another reference or one to an abstract type its prefix does not override.
    fn normalize_ref(&mut self, x: TypeId, depth: u32, expanding: &mut Vec<SymbolId>) -> Option<TypeId> {
        let s = match *self.ty(x) {
            Type::Sym(_, s) => s,
            Type::TypeRef(p, n) => match self.resolve(p, n, true) {
                Some(s) => s,
                None => {
                    let pure = self.name(n).strip_prefix("Impure")?.to_owned();
                    let pure = self.intern_name(&pure);
                    self.resolve(p, pure, true)?
                }
            },
            _ => return None,
        };
        match self.symbol(s).kind {
            Kind::Class | Kind::TypeParam => Some(self.intern_type(Type::Sym(None, s))),
            Kind::Type if s == self.defn().from_java_object => Some(self.intern_type(Type::Sym(None, s))),
            Kind::Type => {
                let prefix = match *self.ty(x) {
                    Type::Sym(p, _) => p,
                    Type::TypeRef(p, _) => Some(p),
                    _ => None,
                };
                let a = match self.alias(s) {
                    Some(a) => self.alias_seen_from(a, prefix, s),
                    None => {
                        let prefix = prefix.filter(|_| matches!(self.ty(x), Type::Sym(..)))?;
                        let name = self.interned_name(s);
                        let member = self.resolve(prefix, name, true).filter(|&m| m != s)?;
                        if self.symbol(member).kind == Kind::Class {
                            return Some(self.intern_type(Type::Sym(None, member)));
                        }
                        let Some(alias) = self.alias(member) else {
                            let rebound = self.intern_type(Type::Sym(Some(prefix), member));
                            return Some(self.normalize_within(rebound, depth, expanding));
                        };
                        self.alias_seen_from(alias, Some(prefix), member)
                    }
                };
                Some(self.normalize_within(a, depth, expanding))
            }
            _ => None,
        }
    }

    /// `alias`, the right-hand side of type member `s`, seen from `prefix` if `s` is a member of
    /// a class.
    fn alias_seen_from(&mut self, alias: TypeId, prefix: Option<TypeId>, s: SymbolId) -> TypeId {
        match (prefix, self.symbol(s).owner) {
            (Some(p), Some(o)) if self.symbol(o).kind == Kind::Class => self.as_seen_from(alias, p, o),
            _ => alias,
        }
    }

    /// The type type alias `s` stands for, unless a type lambda.
    fn alias(&mut self, s: SymbolId) -> Option<TypeId> {
        let a = self.alias_of(s)?;
        self.lambda(a).is_none().then_some(a)
    }
}
