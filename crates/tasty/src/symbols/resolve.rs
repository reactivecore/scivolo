//! Resolving named references (`prefix.name`) to symbols: members of packages, and declared or
//! inherited members of classes and objects.

use super::{Kind, SymbolId, Universe};
use crate::tags::OBJECT;
use crate::types::{NameId, Type, TypeId};

/// How many resolutions may be in progress at once, one inside another.
const MAX_RESOLVING: u32 = 64;

impl Universe {
    /// The symbol the `TypeRef` or `TermRef` `t` refers to, remembered once found.
    pub fn resolve_ref(&mut self, t: TypeId) -> Option<SymbolId> {
        if let Some(&s) = self.resolved.get(&t) {
            return Some(s);
        }
        let s = match *self.types.get(t) {
            Type::TypeRef(p, n) => self.resolve(p, n, true)?,
            Type::TermRef(p, n) => self.resolve(p, n, false)?,
            _ => return None,
        };
        self.resolved.insert(t, s);
        Some(s)
    }

    /// The symbol `prefix.name` refers to, a type symbol if `ty`, else a term symbol; `None` for
    /// a reference whose prefix leads back to itself deeper than `MAX_RESOLVING`.
    pub fn resolve(&mut self, prefix: TypeId, name: NameId, ty: bool) -> Option<SymbolId> {
        if self.resolving >= MAX_RESOLVING {
            return None;
        }
        self.resolving += 1;
        let found = self.resolve_in(prefix, name, ty);
        self.resolving -= 1;
        found
    }

    fn resolve_in(&mut self, prefix: TypeId, name: NameId, ty: bool) -> Option<SymbolId> {
        let owner = self.prefix_owner(prefix)?;
        let wanted = move |u: &Self, s: SymbolId| u.is_type_symbol(s) == ty;
        let found = match self.symbol(owner).kind {
            Kind::Class => self.member_where(owner, name, wanted),
            _ => self.decl(owner, name).ok()?,
        };
        match found.into_iter().find(|&s| wanted(self, s)) {
            None if matches!(self.types.get(prefix), Type::This(_)) => {
                let self_type = self.given_self_type(owner)?;
                self.member_of_type(self_type, name).into_iter().find(|&s| wanted(self, s))
            }
            found => found,
        }
    }

    /// Determines the package `t` refers to: a package, or a path selecting an entered package
    /// from its owner or the owner's `this`, as TASTy refers to `scala.collection`.
    pub fn package_of(&self, t: TypeId) -> Option<SymbolId> {
        match *self.types.get(t) {
            Type::Package(p) => Some(p),
            Type::TermRef(prefix, name) => {
                let owner = match *self.types.get(prefix) {
                    Type::This(o) => self.package_of(o)?,
                    _ => self.package_of(prefix)?,
                };
                let name = self.name(name);
                match owner == self.root() {
                    true => self.package(name),
                    false => self.package(&format!("{}.{name}", self.full_name(owner))),
                }
            }
            _ => None,
        }
    }

    /// The package or class whose members a prefix selects; a package read by name before it
    /// was entered (a JDK package entered on demand) as the package entered since.
    fn prefix_owner(&mut self, prefix: TypeId) -> Option<SymbolId> {
        match *self.types.get(prefix) {
            Type::Package(p) => Some(p),
            Type::PackageName(n) => self.package_or_jdk(n),
            Type::This(c)
            | Type::Super(_, c)
            | Type::Refined(c, ..)
            | Type::Skolem(_, c)
            | Type::Rec(_, c) => self.prefix_owner(c),
            Type::Sym(Some(p), s) => self.param_arg_owner(p, s).or_else(|| self.symbol_owner(s)),
            Type::Sym(None, s) => self.symbol_owner(s),
            Type::TermRef(p, _) => {
                let term = self.resolve_ref(prefix)?;
                if let Some(owner) = self.param_arg_owner(p, term) {
                    return Some(owner);
                }
                match self.overriding_type(p, term) {
                    Some(t) => self.symbol_owner(t),
                    None => self.symbol_owner(term),
                }
            }
            Type::Applied(..) => match self.dealias(prefix) {
                d if d != prefix => self.prefix_owner(d),
                _ => self.class_symbol(prefix),
            },
            _ => self.class_symbol(prefix),
        }
    }

    /// The package of qualified name `name`, a JDK package not entered yet entered with its
    /// enclosing packages, as `java.time` read by name from TASTy.
    fn package_or_jdk(&mut self, name: NameId) -> Option<SymbolId> {
        let full = self.name(name).to_owned();
        if let Some(p) = self.package(&full) {
            return Some(p);
        }
        let mut owner = self.package("")?;
        for part in full.split('.') {
            let part = self.intern_name(part);
            let entered = self.jdk_decl(owner, part);
            owner = entered.into_iter().find(|&s| self.symbol(s).kind == Kind::Package)?;
        }
        Some(owner)
    }

    /// The class of the argument `prefix` gives the class type parameter that value `term` has as
    /// its type, as `IntBuffer` for `p.self` with `class GenBuffer[B](val self: B)` and `p:
    /// GenBuffer[IntBuffer]`; `None` for an argument without one class, as a union.
    fn param_arg_owner(&mut self, prefix: TypeId, term: SymbolId) -> Option<SymbolId> {
        if !matches!(self.symbol(term).kind, Kind::Val | Kind::Param) {
            return None;
        }
        let info = self.info(term);
        let Type::Sym(_, param) = *self.types.get(info) else { return None };
        let arg = self.arg_for_param(prefix, param)?;
        if self.bounds(arg).is_some() {
            return None;
        }
        self.prefix_owner(arg)
    }

    /// The type member of the class of `prefix` that overrides the abstract type member of its
    /// own class that value `term` has as its type, as `Ref.BT` for `p.binder` with `val binder:
    /// BT` of `Bound` and `p: Ref`; `None` if `term`'s type is no such member, or one of an
    /// enclosing class that `prefix`'s class does not derive from.
    fn overriding_type(&mut self, prefix: TypeId, term: SymbolId) -> Option<SymbolId> {
        if self.symbol(term).kind != Kind::Val || self.symbol(term).flags.has(OBJECT) {
            return None;
        }
        let info = self.info(term);
        let Type::Sym(Some(this), declared) = *self.types.get(info) else { return None };
        let Type::This(this_class) = *self.types.get(this) else { return None };
        if self.symbol(declared).kind != Kind::Type {
            return None;
        }
        let this_class = self.class_symbol(this_class)?;
        let owner = self.prefix_owner(prefix)?;
        if !self.derives_from(owner, this_class) {
            return None;
        }
        let name = self.symbol(declared).name.clone();
        let found = self.member_where(owner, name.as_str(), |u, s| u.symbol(s).kind == Kind::Type);
        found.into_iter().next().filter(|&s| s != declared)
    }

    /// The package or class whose members a path to `s` selects: `s` itself, an object's class,
    /// the class of a value's type, the class a refinement or recursive type that is an abstract
    /// type's upper bound or a transparent alias refines (`Box` of `T <: Box { def a: A }`).
    fn symbol_owner(&mut self, s: SymbolId) -> Option<SymbolId> {
        match self.symbol(s).kind {
            Kind::Class | Kind::Package => Some(s),
            Kind::Val if self.symbol(s).flags.has(OBJECT) => self.module_class(s),
            Kind::Val | Kind::Param | Kind::Def => {
                let info = self.info(s);
                self.prefix_owner(info)
            }
            Kind::Type | Kind::TypeParam => {
                let t = self.intern_type(Type::Sym(None, s));
                if let Some(c) = self.class_symbol(t) {
                    return Some(c);
                }
                let info = self.info(s);
                let hi = match *self.types.get(info) {
                    Type::Bounds(_, hi) => self.dealias(hi),
                    Type::Alias(_) => self.dealias(t),
                    _ => return None,
                };
                match self.types.get(hi) {
                    Type::Rec(..) | Type::Refined(..) => self.prefix_owner(hi),
                    _ => None,
                }
            }
        }
    }
}
