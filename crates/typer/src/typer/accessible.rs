// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//! Whether a member is accessible (dotty's `isAccessibleFrom`, `accessBoundary`).

use super::{Refusal, Typer};
use crate::ctx::Ctx;
use crate::protected_access::host_for_accessor_of;
use names::nme;
use tasty::tags::{PRIVATE, PRIVATEqualified, PROTECTED, PROTECTEDqualified};
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Whether `sym` may be referred to from `ctx` through some prefix.
    pub fn is_accessible(&mut self, sym: SymbolId, ctx: Ctx) -> bool {
        self.is_accessible_from(sym, None, ctx)
    }

    /// Whether `sym` may be referred to from `ctx` through `prefix`, a `this` prefix if `None`
    /// (dotty's `isAccessibleFrom`, its `Local` rules in `unset_local`).
    pub fn is_accessible_from(&mut self, sym: SymbolId, prefix: Option<TypeId>, ctx: Ctx) -> bool {
        self.is_within_boundary(sym, ctx) || self.is_protected_accessible(sym, prefix, ctx)
    }

    /// Whether protected `sym` may be referred to from `ctx` through `prefix`, a `this` prefix if
    /// `None`, as a protected member, also when it is `Local` (dotty's `isAccessibleFrom`).
    pub fn is_protected_accessible(&mut self, sym: SymbolId, prefix: Option<TypeId>, ctx: Ctx) -> bool {
        let flags = self.u.symbol(sym).flags;
        if !(flags.has(PROTECTED) || flags.has(PROTECTEDqualified)) {
            return false;
        }
        match prefix.map(|p| self.u.ty(p)) {
            Some(Type::This(_)) => true,
            None | Some(Type::Super(..)) => self.enclosing_sub_class(sym, ctx).is_some(),
            Some(_) => self.is_protected_access_ok(sym, prefix, ctx),
        }
    }

    /// The alternatives of `syms` accessible through `prefix` in `ctx`, all of them if none is
    /// (dotty's `accessibleFrom` on a denotation).
    pub fn accessible_alternatives(
        &mut self,
        syms: Vec<SymbolId>,
        prefix: TypeId,
        ctx: Ctx,
    ) -> Vec<SymbolId> {
        if syms.len() < 2 {
            return syms;
        }
        let accessible: Vec<SymbolId> =
            syms.iter().copied().filter(|&s| self.is_selectable(s, prefix, ctx)).collect();
        if accessible.is_empty() { syms } else { accessible }
    }

    /// Whether `sym` is public or `ctx` is inside its access boundary or the boundary's companion,
    /// a class file's package boundary not including its subpackages.
    pub fn is_within_boundary(&mut self, sym: SymbolId, ctx: Ctx) -> bool {
        let Some(boundary) = self.access_boundary(sym) else { return true };
        self.is_within(boundary, sym, ctx)
    }

    /// Whether `ctx` is inside `boundary`, the access boundary of `sym`, or its companion; for a
    /// Java member with a package boundary, inside that package only.
    fn is_within(&mut self, boundary: SymbolId, sym: SymbolId, ctx: Ctx) -> bool {
        let kind = self.u.symbol(boundary).kind;
        if kind == tasty::Kind::Package && self.u.is_java_defined(sym) {
            return self.enclosing_package(ctx.owner) == boundary;
        }
        kind.is_term()
            || self.access_within(boundary, ctx)
            || self.linked_class(boundary).is_some_and(|linked| self.access_within(linked, ctx))
    }

    /// The class, package or term up to which `sym` is accessible, `None` if it is public, a
    /// protected static Java member, a JDK class Scala Native defines under another name or a
    /// private javalib object of a public JDK class (dotty's `accessBoundary(owner)`).
    pub fn access_boundary(&mut self, sym: SymbolId) -> Option<SymbolId> {
        let (owner, flags) = (self.u.symbol(sym).owner?, self.u.symbol(sym).flags);
        if flags.has(PRIVATE) {
            return Some(owner);
        }
        if flags.has(PROTECTED) && self.u.is_module_class(owner) && self.u.is_java_defined(sym) {
            return None;
        }
        if let Some(&within) = self.syms.private_within.get(&sym) {
            return Some(within);
        }
        if flags.has(PRIVATEqualified) || flags.has(PROTECTEDqualified) {
            if self.u.is_class(sym) && tasty::defined_name(&self.u.full_name(sym)).is_some()
                || self.u.is_jdk_public_object(sym)
            {
                return None;
            }
            return Some(self.u.access_qualifier(sym).unwrap_or(owner));
        }
        flags.has(PROTECTED).then_some(owner)
    }

    /// Whether `ctx`'s owner is `boundary` or inside it, or, compiling javalib, inside the class
    /// javalib defines JDK class `boundary` as (dotty's `accessWithin`).
    fn access_within(&self, boundary: SymbolId, ctx: Ctx) -> bool {
        let defined = match self.u.javalib_sources() && self.u.is_class(boundary) {
            true => tasty::defined_name(&self.u.full_name(boundary)),
            false => None,
        };
        let mut o = Some(ctx.owner);
        while let Some(s) = o {
            if s == boundary || defined.is_some_and(|d| self.u.is_class(s) && self.u.full_name(s) == d) {
                return true;
            }
            o = self.u.symbol(s).owner;
        }
        false
    }

    /// The companion of class `c`: the class of its object, or the class of the object it is,
    /// in the same scope if `c` is local (dotty's `linkedClass`).
    pub fn linked_class(&mut self, c: SymbolId) -> Option<SymbolId> {
        if !self.u.is_class(c) {
            return None;
        }
        let module_class = self.u.is_module_class(c);
        let owner = self.u.symbol(c).owner?;
        if !matches!(self.u.symbol(owner).kind, tasty::Kind::Class | tasty::Kind::Package) {
            let name = &self.u.symbol(c).name;
            let name = match module_class {
                true => tasty::module_name(name)?.to_owned(),
                false => tasty::module_class_name(name),
            };
            let u = &*self.u;
            return self
                .levels
                .scope_mate(c, &name, |s| u.is_class(s) && u.is_module_class(s) != module_class);
        }
        if module_class {
            return self.u.companion_class(c);
        }
        let module = self.u.companion_module(c)?;
        self.u.module_class(module)
    }

    /// The innermost class enclosing `ctx` that derives from `sym`'s owner (dotty's
    /// `enclosingSubClass`).
    pub fn enclosing_sub_class(&mut self, sym: SymbolId, ctx: Ctx) -> Option<SymbolId> {
        let owner = self.u.symbol(sym).owner?;
        let mut o = Some(ctx.owner);
        while let Some(s) = o {
            if self.u.is_class(s) && self.u.derives_from(s, owner) {
                return Some(s);
            }
            o = self.u.symbol(s).owner;
        }
        None
    }

    /// Whether protected `sym` may be selected from `prefix` in `ctx` (dotty's
    /// `isProtectedAccessOK`, package objects left out).
    fn is_protected_access_ok(&mut self, sym: SymbolId, prefix: Option<TypeId>, ctx: Ctx) -> bool {
        let Some(cls) = self.enclosing_sub_class(sym, ctx) else { return false };
        let s = self.u.symbol(sym);
        if s.kind.is_type() || s.owner.is_some_and(|o| self.u.is_module_class(o)) {
            return true;
        }
        let constructor_in_super_call = s.name == nme::CONSTRUCTOR && self.super_call_class(ctx).is_some();
        let pre = prefix.map(|p| self.u.widen(p)).and_then(|p| self.u.class_symbol(p));
        constructor_in_super_call || pre.is_some_and(|p| self.u.derives_from(p, cls))
    }

    /// Whether `ctx` is inside the access boundary of protected `sym` seen from its package, which
    /// a plain `protected` widens to that package (dotty's `ProtectedAccessors.insideBoundaryOf`).
    fn inside_boundary_of(&mut self, sym: SymbolId, ctx: Ctx) -> bool {
        let Some(mut boundary) = self.access_boundary(sym) else { return true };
        let owner = self.u.symbol(sym).owner;
        if self.u.symbol(sym).flags.has(PROTECTED) && Some(boundary) == owner {
            boundary = self.enclosing_package(boundary);
        }
        self.is_within(boundary, sym, ctx)
    }

    /// The class whose primary constructor owns `ctx`, the context of its parent calls (dotty's
    /// `isSuperCallContext`).
    fn super_call_class(&self, ctx: Ctx) -> Option<SymbolId> {
        let c = self.u.symbol(ctx.owner).owner?;
        (self.syms.primary_ctors.get(&c) == Some(&ctx.owner)).then_some(c)
    }

    /// Refuses protected `sym` selected from a path of type `qual_tpe` other than `this` or
    /// `super`, outside its access boundary, from a class not deriving from its owner, a class,
    /// unless the path derives from the class hosting its accessor, or it is a constructor of a
    /// parent of the class whose parent calls `ctx` is in and `new` the qualifier (dotty's
    /// `ProtectedAccessors.needsAccessor`).
    pub fn check_protected_path(
        &mut self,
        sym: SymbolId,
        qual_tpe: TypeId,
        new: bool,
        ctx: Ctx,
    ) -> Result<(), Refusal> {
        let flags = self.u.symbol(sym).flags;
        if !(flags.has(PROTECTED) || flags.has(PROTECTEDqualified))
            || matches!(self.u.ty(qual_tpe), Type::This(_) | Type::Super(..))
            || self.inside_boundary_of(sym, ctx)
        {
            return Ok(());
        }
        let parent = self.u.symbol(sym).owner;
        let enclosing = self.enclosing_class(ctx.owner);
        if parent.is_some_and(|p| self.u.is_trait(p) || enclosing.is_some_and(|c| self.u.derives_from(c, p)))
        {
            return Ok(());
        }

        let host = enclosing.and_then(|c| host_for_accessor_of(self.u, sym, c));
        let qual_class = self.u.widen(qual_tpe);
        let qual_class = self.u.class_symbol(qual_class);
        if host.zip(qual_class).is_some_and(|(h, q)| self.u.derives_from(q, h)) {
            return Ok(());
        }
        let super_call = new
            && self.u.symbol(sym).name == nme::CONSTRUCTOR
            && self.super_call_class(ctx).zip(parent).is_some_and(|(c, p)| self.u.derives_from(c, p));
        if super_call { Ok(()) } else { Err(Refusal::gap("protected member through a path")) }
    }
}
