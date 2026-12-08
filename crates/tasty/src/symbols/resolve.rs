//! Resolving named references (`prefix.name`) to symbols: members of packages, and declared or
//! inherited members of classes and objects.

use super::{Kind, SymbolId, Universe};
use crate::tags::OBJECT;
use crate::types::{NameId, Type, TypeId};

/// How many resolutions may be in progress at once, one inside another.
const MAX_RESOLVING: u32 = 64;

/// The member a prefix is resolved for, if any: its name and whether it is a type.
type Wanted = Option<(NameId, bool)>;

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
        let owner = self.prefix_owner(prefix, Some((name, ty)))?;
        match self.member_in(owner, name, ty) {
            None if matches!(self.types.get(prefix), Type::This(_)) => {
                let self_type = self.given_self_type(owner)?;
                let found = self.member_of_type(self_type, name);
                found.into_iter().find(|&s| self.is_type_symbol(s) == ty)
            }
            found => found,
        }
    }

    /// The member `name` of package or class `owner`, a type symbol if `ty`, else a term symbol.
    fn member_in(&mut self, owner: SymbolId, name: NameId, ty: bool) -> Option<SymbolId> {
        let wanted = move |u: &Self, s: SymbolId| u.is_type_symbol(s) == ty;
        let found = match self.symbol(owner).kind {
            Kind::Class => self.member_where(owner, name, wanted),
            _ => self.decl(owner, name).ok()?,
        };
        found.into_iter().find(|&s| wanted(self, s))
    }

    /// The package or class whose members a prefix selects; a package read by name before it
    /// was entered (a JDK package entered on demand) as the package entered since; of an
    /// intersection, the owner of the `wanted` member as `and_owner` finds it.
    fn prefix_owner(&mut self, prefix: TypeId, wanted: Wanted) -> Option<SymbolId> {
        match *self.types.get(prefix) {
            Type::Package(p) => Some(p),
            Type::PackageName(n) => self.package_or_jdk(n),
            Type::This(c)
            | Type::Super(_, c)
            | Type::Refined(c, ..)
            | Type::Skolem(_, c)
            | Type::Rec(_, c) => self.prefix_owner(c, wanted),
            Type::Sym(Some(p), s) => {
                self.param_arg_owner(p, s, wanted).or_else(|| self.symbol_owner(s, wanted))
            }
            Type::Sym(None, s) => self.symbol_owner(s, wanted),
            Type::TermRef(p, _) => {
                let term = self.resolve_ref(prefix)?;
                if let Some(owner) = self.param_arg_owner(p, term, wanted) {
                    return Some(owner);
                }
                match self.overriding_type(p, term) {
                    Some(t) => self.symbol_owner(t, wanted),
                    None => self.symbol_owner(term, wanted),
                }
            }
            Type::And(l, r) if let Some((name, ty)) = wanted => self.and_owner(l, r, name, ty),
            Type::Applied(..) => match self.dealias(prefix) {
                d if d != prefix => self.prefix_owner(d, wanted),
                _ => self.class_symbol(prefix),
            },
            _ => self.class_symbol(prefix),
        }
    }

    /// The owner of member `name` of intersection `l & r`: of the part that has it, of the part
    /// whose member is the other's or overrides it; `None` for two unrelated members, as `A` of
    /// `Box & Other` with `trait Box { type A }` and `trait Other { type A <: String }`.
    fn and_owner(&mut self, l: TypeId, r: TypeId, name: NameId, ty: bool) -> Option<SymbolId> {
        let wanted = Some((name, ty));
        let left = self.prefix_owner(l, wanted);
        let right = self.prefix_owner(r, wanted);
        let in_left = left.and_then(|o| self.member_in(o, name, ty));
        let in_right = right.and_then(|o| self.member_in(o, name, ty));
        let (Some(a), Some(b)) = (in_left, in_right) else {
            return if in_left.is_some() { left } else { right.or(left) };
        };
        let (a_owner, b_owner) = (self.symbol(a).owner?, self.symbol(b).owner?);
        if a == b || self.derives_from(a_owner, b_owner) {
            left
        } else if self.derives_from(b_owner, a_owner) {
            right
        } else {
            None
        }
    }

    /// The class of the argument `prefix` gives the class type parameter that value `term` has as
    /// its type, as `IntBuffer` for `p.self` with `class GenBuffer[B](val self: B)` and `p:
    /// GenBuffer[IntBuffer]`; `None` for an argument without one class, as a union.
    fn param_arg_owner(&mut self, prefix: TypeId, term: SymbolId, wanted: Wanted) -> Option<SymbolId> {
        if !matches!(self.symbol(term).kind, Kind::Val | Kind::Param) {
            return None;
        }
        let info = self.info(term);
        let Type::Sym(_, param) = *self.types.get(info) else { return None };
        let arg = self.arg_for_param(prefix, param)?;
        if self.bounds(arg).is_some() {
            return None;
        }
        self.prefix_owner(arg, wanted)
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
        let owner = self.prefix_owner(prefix, None)?;
        if !self.derives_from(owner, this_class) {
            return None;
        }
        let name = self.symbol(declared).name.clone();
        let found = self.member_where(owner, name.as_str(), |u, s| u.symbol(s).kind == Kind::Type);
        found.into_iter().next().filter(|&s| s != declared)
    }

    /// The package or class whose members a path to `s` selects: `s` itself, an object's class,
    /// the class of a value's type, the class a refinement or recursive type that is an abstract
    /// type's upper bound or a transparent alias refines (`Box` of `T <: Box { def a: A }`), or
    /// the owner of the `wanted` member in an intersection that is one.
    fn symbol_owner(&mut self, s: SymbolId, wanted: Wanted) -> Option<SymbolId> {
        match self.symbol(s).kind {
            Kind::Class | Kind::Package => Some(s),
            Kind::Val if self.symbol(s).flags.has(OBJECT) => self.module_class(s),
            Kind::Val | Kind::Param | Kind::Def => {
                let info = self.info(s);
                self.prefix_owner(info, wanted)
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
                    Type::Rec(..) | Type::Refined(..) | Type::And(..) => self.prefix_owner(hi, wanted),
                    _ => None,
                }
            }
        }
    }
}
