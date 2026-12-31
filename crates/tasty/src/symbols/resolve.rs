//! Resolving named references (`prefix.name`) to symbols: members of packages, and declared or
//! inherited members of classes and objects.

use super::{Kind, SymbolId, Universe};
use crate::tags::{OBJECT, PRIVATE};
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
            Type::TermRef(p, n) if self.is_root_path(p, n) => self.root(),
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
            self.budgets.resolution_cuts += 1;
            return None;
        }
        self.resolving += 1;
        let found = self.resolve_in(prefix, name, ty);
        self.resolving -= 1;
        if found.is_none() {
            self.note_unresolved(prefix, name);
        }
        found
    }

    fn resolve_in(&mut self, prefix: TypeId, name: NameId, ty: bool) -> Option<SymbolId> {
        let Some(owner) = self.prefix_owner(prefix, Some((name, ty))) else {
            return if ty { None } else { self.joint_value(prefix, name) };
        };
        let own = self.member_in(owner, name, ty);
        if !matches!(self.types.get(prefix), Type::This(_))
            || own.is_some_and(|m| self.symbol(m).kind != Kind::Val)
        {
            return own;
        }
        if !ty && let Some(value) = self.self_value(owner, name) {
            return Some(value);
        }
        own.or_else(|| {
            let self_type = self.given_self_type(owner)?;
            if ty
                && matches!(self.types.get(self_type), Type::And(..))
                && let Some(member) = self.resolve(self_type, name, ty)
            {
                return Some(member);
            }
            let found = self.member_of_type(self_type, name);
            found.into_iter().find(|&s| self.is_type_symbol(s) == ty)
        })
    }

    /// The member `name` of package or class `owner`, a type symbol if `ty`, else a term symbol;
    /// of a package whose own member of that name has the other kind, its package objects'; one
    /// typing knows before one lowering entered, as object `s` of trait `T` for `d.s` of
    /// `object d extends T`, whose class gets a lazy value `s`.
    fn member_in(&mut self, owner: SymbolId, name: NameId, ty: bool) -> Option<SymbolId> {
        let wanted = move |u: &Self, s: SymbolId| u.is_type_symbol(s) == ty;
        let typed = move |u: &Self, s: SymbolId| wanted(u, s) && !u.phases.transformed.contains(&s);
        let found = match self.symbol(owner).kind {
            Kind::Class => match self.member_where(owner, name, typed) {
                found if found.is_empty() => self.member_where(owner, name, wanted),
                found => found,
            },
            _ => self.decl(owner, name).ok()?,
        };
        found.into_iter().find(|&s| wanted(self, s)).or_else(|| self.package_object_member(owner, name, ty))
    }

    /// The package or class whose members a prefix selects; a package read by name before it
    /// was entered (a JDK package entered on demand) as the package entered since; of an
    /// intersection, the owner of the `wanted` member as `and_owner` finds it; of a union, that of
    /// its join (dotty's `goOr` of `findMember`).
    fn prefix_owner(&mut self, prefix: TypeId, wanted: Wanted) -> Option<SymbolId> {
        match *self.types.get(prefix) {
            Type::Package(p) => Some(p),
            Type::PackageName(n) => self.package_or_jdk(n),
            Type::This(c)
            | Type::Super(_, c)
            | Type::Refined(c, ..)
            | Type::Skolem(_, c)
            | Type::Annotated(c, _)
            | Type::Rec(_, c) => self.prefix_owner(c, wanted),
            Type::Sym(Some(p), s) => self.path_owner(prefix, (p, s), wanted),
            Type::Sym(None, s) => self.symbol_owner(s, wanted),
            Type::TermRef(p, _) => {
                let term = self.resolve_ref(prefix)?;
                self.path_owner(prefix, (p, term), wanted)
            }
            Type::And(l, r) if let Some(wanted) = wanted => self.and_owner(prefix, (l, r), wanted),
            Type::Or(..) => match self.join(prefix) {
                Some(joined) if joined != prefix => self.prefix_owner(joined, wanted),
                _ => self.class_symbol(prefix),
            },
            Type::Applied(..) => match self.dealias(prefix) {
                d if d != prefix => self.prefix_owner(d, wanted),
                _ => self.class_symbol(prefix),
            },
            _ => self.class_symbol(prefix),
        }
    }

    /// The owner whose members path `path`, `s` selected on `p`, selects: for a value, that of its
    /// type seen from `p`, as object `c` for `l.in.in` with `val in: A { val in: c.type }` in the
    /// class of `l`, for an alias seen from `p`, that of the type it stands for (dotty's
    /// `NamedType.underlying`), else that of the declared type of `s`, or of the abstract type by
    /// which the class of `p` overrides it, as `BT <: Lambda` of `Ref` for `r.BT` with `r: Ref`
    /// and `type BT` in a parent of `Ref`.
    fn path_owner(&mut self, path: TypeId, (p, s): (TypeId, SymbolId), wanted: Wanted) -> Option<SymbolId> {
        let seen = match self.symbol(s).kind {
            Kind::Val | Kind::Param if !self.symbol(s).flags.has(OBJECT) => self.term_type(Some(p), s),
            Kind::Type => self.dealias(path),
            _ => path,
        };
        if seen != path
            && let Some(owner) = self.prefix_owner(seen, wanted)
        {
            return Some(owner);
        }
        let overriding = self.overriders(p, s).first().map(|&(m, _)| m);
        self.symbol_owner(overriding.unwrap_or(s), wanted)
    }

    /// The owner of member `name` of intersection `and`, `l & r`: of the part that has it, of the
    /// part whose member is the other's or overrides it, or is not private as the other's; of two unrelated type members, as `A`
    /// of `Box & Other` with `trait Box { type A }` and `trait Other { type A <: String }`, of
    /// the one `joint_type_member` picks; `None` for two unrelated term members or aliases that
    /// `conflicting_aliases` finds.
    fn and_owner(
        &mut self,
        and: TypeId,
        (l, r): (TypeId, TypeId),
        wanted: (NameId, bool),
    ) -> Option<SymbolId> {
        let (name, ty) = wanted;
        let left = self.prefix_owner(l, Some(wanted));
        let right = self.prefix_owner(r, Some(wanted));
        let in_left = left.and_then(|o| self.member_in(o, name, ty));
        let in_right = right.and_then(|o| self.member_in(o, name, ty));
        let (Some(a), Some(b)) = (in_left, in_right) else {
            return if in_left.is_some() { left } else { right.or(left) };
        };
        let private = [a, b].map(|m| self.symbol(m).flags.has(PRIVATE));
        if private[0] != private[1] {
            return if private[0] { right } else { left };
        }
        let (a_owner, b_owner) = (self.symbol(a).owner?, self.symbol(b).owner?);
        if a == b || self.derives_from(a_owner, b_owner) {
            left
        } else if self.derives_from(b_owner, a_owner) {
            right
        } else if ty && self.conflicting_aliases((l, a), (r, b)) {
            None
        } else if ty && self.joint_type_member(and, (a, b)) == a {
            left
        } else if ty {
            right
        } else {
            None
        }
    }

    /// Picks the symbol of the joint member of intersection `and` that unrelated type members
    /// `a` and `b` of its sides give (dotty's `symScore` in `Denotation.meet`): a concrete one
    /// over an abstract one, else the one whose owner comes first in `and`'s base classes. Its
    /// bounds are those `overriding_bounds` meets.
    pub fn joint_type_member(&mut self, and: TypeId, (a, b): (SymbolId, SymbolId)) -> SymbolId {
        let concrete = |u: &mut Self, s| u.symbol(s).kind == Kind::Class || u.alias_of(s).is_some();
        match (concrete(self, a), concrete(self, b)) {
            (true, false) => return a,
            (false, true) => return b,
            _ => {}
        }
        let (oa, ob) = (self.symbol(a).owner, self.symbol(b).owner);
        let first = self.base_classes(and).into_iter().find(|&c| Some(c) == oa || Some(c) == ob);
        if first.is_some() && first == ob { b } else { a }
    }

    /// The package or class whose members a path to `s` selects: `s` itself, an object's class,
    /// the class of a value's type, the class a refinement or recursive type that is an abstract
    /// type's upper bound or a transparent alias refines (`Box` of `T <: Box { def a: A }`), the
    /// class of a singleton that is one (`T <: c.type`), or the owner of the `wanted` member in an
    /// intersection that is one; `None` for a type bounded by itself (`A <: A & { type R }`)
    /// inside its own bound.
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
                let followed = match *self.types.get(hi) {
                    Type::Rec(..) | Type::Refined(..) | Type::And(..) | Type::TermRef(..) => true,
                    Type::Sym(_, x) => self.symbol(x).kind.is_term(),
                    _ => false,
                };
                if !followed {
                    return None;
                }
                if self.resolving_bounds.contains(&s) {
                    self.budgets.resolution_cuts += 1;
                    return None;
                }
                self.resolving_bounds.push(s);
                let owner = self.prefix_owner(hi, wanted);
                self.resolving_bounds.pop();
                owner
            }
        }
    }
}
