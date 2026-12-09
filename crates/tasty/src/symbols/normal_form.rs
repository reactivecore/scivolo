// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The normal form in which member types are matched.

use super::{Kind, SymbolId, Universe};
use crate::types::{Type, TypeId};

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
            Type::Applied(tycon, args) => {
                let alias = match *u.ty(tycon) {
                    Type::Sym(_, s) => Some(s),
                    Type::TypeRef(p, n) => u.resolve(p, n, true),
                    _ => None,
                }
                .filter(|&s| u.symbol(s).kind == Kind::Type);
                if alias.is_some_and(|s| expanding.contains(&s)) {
                    return None;
                }
                let args = u.types_of(args).to_vec();
                let expanded = match u.lambda(tycon).map(|l| (l.binder, l.names(), l.result)) {
                    Some((binder, names, result)) => u.subst(result, binder, &names, &args),
                    _ => match u.expand(tycon, &args).filter(|&e| u.bounds(e).is_none()) {
                        Some(e) => e,
                        None => {
                            let Type::Sym(Some(prefix), s) = *u.ty(tycon) else {
                                return None;
                            };
                            let name = u.interned_name(s);
                            let member = u.resolve(prefix, name, true).filter(|&m| m != s)?;
                            let tycon = u.intern_type(Type::Sym(Some(prefix), member));
                            u.expand(tycon, &args).unwrap_or_else(|| u.intern_applied(tycon, &args))
                        }
                    },
                };
                let expanded = u.normalized(expanded);
                expanding.extend(alias);
                let normal = u.normalize_within(expanded, depth, expanding);
                expanding.truncate(expanding.len() - usize::from(alias.is_some()));
                Some(normal)
            }
            Type::Sym(_, _) | Type::TypeRef(_, _) => {
                let s = match *u.ty(x) {
                    Type::Sym(_, s) => s,
                    Type::TypeRef(p, n) => match u.resolve(p, n, true) {
                        Some(s) => s,
                        None => {
                            let pure = u.name(n).strip_prefix("Impure")?.to_owned();
                            let pure = u.intern_name(&pure);
                            u.resolve(p, pure, true)?
                        }
                    },
                    _ => return None,
                };
                match u.symbol(s).kind {
                    Kind::Class | Kind::TypeParam => Some(u.intern_type(Type::Sym(None, s))),
                    Kind::Type if s == u.defn().from_java_object => Some(u.intern_type(Type::Sym(None, s))),
                    Kind::Type => {
                        let prefix = match *u.ty(x) {
                            Type::Sym(p, _) => p,
                            Type::TypeRef(p, _) => Some(p),
                            _ => None,
                        };
                        let a = match u.alias(s) {
                            Some(a) => u.alias_seen_from(a, prefix, s),
                            None => {
                                let prefix = prefix.filter(|_| matches!(u.ty(x), Type::Sym(..)))?;
                                let name = u.interned_name(s);
                                let member = u.resolve(prefix, name, true).filter(|&m| m != s)?;
                                if u.symbol(member).kind == Kind::Class {
                                    return Some(u.intern_type(Type::Sym(None, member)));
                                }
                                let Some(alias) = u.alias(member) else {
                                    let rebound = u.intern_type(Type::Sym(Some(prefix), member));
                                    return Some(u.normalize_within(rebound, depth, expanding));
                                };
                                u.alias_seen_from(alias, Some(prefix), member)
                            }
                        };
                        Some(u.normalize_within(a, depth, expanding))
                    }
                    _ => None,
                }
            }
            _ => None,
        })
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
