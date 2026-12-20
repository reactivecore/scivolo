// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Checks of references: access, values, `Local` members; the accessible members selected.

use super::{Pt, Refusal, Typer};
use crate::ctx::Ctx;
use names::nme;
use syntax::ast::flags as f;
use syntax::config::Features;
use tasty::{SymbolId, Type, TypeId, Universe};

/// The refusal of a reference to a member inaccessible where it is made.
pub const INACCESSIBLE_MEMBER: Refusal = Refusal::gap("inaccessible member");

impl Typer<'_> {
    /// Checks a reference to `sym` through `prefix` from `ctx`: accessible, and inside the subset
    /// as far as inlining goes.
    pub fn check_reference(
        &mut self,
        sym: SymbolId,
        prefix: Option<TypeId>,
        ctx: Ctx,
    ) -> Result<(), Refusal> {
        if !self.is_accessible_from(sym, prefix, ctx) {
            return Err(INACCESSIBLE_MEMBER);
        }
        self.check_synthetic_reference(sym, prefix, ctx)
    }

    /// `check_reference` without the access check, for references dotty builds typed.
    pub fn check_synthetic_reference(
        &mut self,
        sym: SymbolId,
        prefix: Option<TypeId>,
        ctx: Ctx,
    ) -> Result<(), Refusal> {
        self.check_inline_reference(sym, ctx)?;
        self.check_self_members(sym, prefix)?;
        self.unset_local(sym, prefix, ctx)
    }

    /// Checks that term `name` for `sym`, neither a qualifier nor applied to (type) arguments by
    /// `pt`, is a value: no package, nor a Java class's object (dotty's `checkValue`).
    pub fn check_value(
        &mut self,
        sym: SymbolId,
        name: syntax::ast::TName,
        pt: Pt,
        ctx: Ctx,
    ) -> Result<(), Refusal> {
        let applied = matches!(pt, Pt::Fun(_) | Pt::PolyFun(_));
        if name.is_type || applied || ctx.mode.is(crate::ctx::Mode::QUALIFIER) {
            return Ok(());
        }
        if self.u.symbol(sym).kind == tasty::Kind::Package {
            return Err(Refusal::gap("package used as a value"));
        }
        if self.u.symbol(sym).flags.has(tasty::tags::OBJECT) && self.is_java_class_name(sym) {
            return Err(Refusal::gap("object of a Java class used as a value"));
        }
        Ok(())
    }

    /// The package object of package `sym` used as a value, if `packageObjectValues` makes it
    /// the value (dotty's `checkValue`).
    pub fn package_object_value(&mut self, sym: SymbolId, ctx: Ctx) -> Option<SymbolId> {
        if self.u.symbol(sym).kind != tasty::Kind::Package
            || !self.feature_enabled(Features::PACKAGE_OBJECT_VALUES, "experimental.packageObjectValues", ctx)
        {
            return None;
        }
        let objects = self.package_members(sym, "package");
        objects
            .into_iter()
            .find(|&s| !self.u.is_type_symbol(s) && self.u.symbol(s).flags.has(tasty::tags::OBJECT))
    }

    /// Whether `sym` is accessible through `prefix` from `ctx` and not kept `Local` from it, or
    /// accessible there as a protected member (dotty's `isAccessibleFrom`).
    pub fn is_selectable(&mut self, sym: SymbolId, prefix: TypeId, ctx: Ctx) -> bool {
        self.is_accessible_from(sym, Some(prefix), ctx)
            && (!(self.is_foreign_local(sym, prefix, ctx) && self.keeps_local(sym))
                || self.is_protected_accessible(sym, Some(prefix), ctx))
    }

    /// Whether one of `syms`, members `name` of `qual_tpe`, or one of the non-private members
    /// `name` it inherits is accessible in `ctx`.
    pub fn has_selectable(&mut self, syms: &[SymbolId], qual_tpe: TypeId, name: &str, ctx: Ctx) -> bool {
        syms.iter().any(|&s| self.is_selectable(s, qual_tpe, ctx))
            || !self.inherited_selectable(syms, qual_tpe, name, ctx).is_empty()
    }

    /// The alternatives of `syms`, members `name` of `qual_tpe`, accessible in `ctx`, else the
    /// accessible non-private ones it inherits, else all of `syms` (dotty's `accessibleType`).
    pub fn accessible_or_inherited(
        &mut self,
        syms: Vec<SymbolId>,
        qual_tpe: TypeId,
        name: &str,
        ctx: Ctx,
    ) -> Vec<SymbolId> {
        if syms.iter().any(|&s| self.is_selectable(s, qual_tpe, ctx)) {
            return self.accessible_alternatives(syms, qual_tpe, ctx);
        }
        let inherited = self.inherited_selectable(&syms, qual_tpe, name, ctx);
        if inherited.is_empty() { syms } else { inherited }
    }

    /// The non-private members `name` of `qual_tpe` of the kind of `syms`, accessible in `ctx`,
    /// else those an inaccessible concrete member hides, as `Object.clone` hides that of
    /// `java.text.CharacterIterator` in an interface extending it (`isHidden` of dotty's `meet`).
    fn inherited_selectable(
        &mut self,
        syms: &[SymbolId],
        qual_tpe: TypeId,
        name: &str,
        ctx: Ctx,
    ) -> Vec<SymbolId> {
        let is_type = syms.first().is_some_and(|&s| self.u.is_type_symbol(s));
        let selectable = |t: &mut Self, mut members: Vec<SymbolId>| {
            members.retain(|&s| t.u.is_type_symbol(s) == is_type && t.is_selectable(s, qual_tpe, ctx));
            members
        };
        let members = self.non_private_members(qual_tpe, name);
        let found = selectable(self, members);
        if !found.is_empty() {
            return found;
        }
        let first = self.u.member_of_type(qual_tpe, name);
        selectable(self, first)
    }

    /// Drops `Local` from member `sym` accessed through `prefix`, not its owner's `this`, from
    /// inside its access boundary, if it may lose it.
    fn unset_local(&mut self, sym: SymbolId, prefix: Option<TypeId>, ctx: Ctx) -> Result<(), Refusal> {
        if !prefix.is_some_and(|p| self.is_foreign_local(sym, p, ctx)) {
            return Ok(());
        }
        if self.keeps_local(sym) {
            return match self.is_protected_accessible(sym, prefix, ctx) {
                true => Ok(()),
                false => Err(INACCESSIBLE_MEMBER),
            };
        }
        let flags = self.syms.flags[&sym];
        self.syms.set_flags(self.u, sym, flags.and_not(f::LOCAL));
        Ok(())
    }

    /// Whether `Local` member `sym` is selected through `prefix`, not its owner's `this`, from
    /// inside its access boundary, a class: a protected one selected from a subclass is not.
    fn is_foreign_local(&mut self, sym: SymbolId, prefix: TypeId, ctx: Ctx) -> bool {
        let Some(owner) = self.u.symbol(sym).owner else { return false };
        if !self.u.symbol(sym).flags.has(tasty::tags::LOCAL) || self.is_privileged_prefix(prefix, owner) {
            return false;
        }
        let class_boundary = self.access_boundary(sym).is_some_and(|b| !self.u.symbol(b).kind.is_term());
        class_boundary && self.is_within_boundary(sym, ctx)
    }

    /// Whether `sym` may not lose `Local` (dotty's `canBeLocal`): not a script member, a
    /// constructor, or a parameter or its accessor.
    fn keeps_local(&self, sym: SymbolId) -> bool {
        let name = &self.u.symbol(sym).name;
        name == nme::CONSTRUCTOR
            || name == nme::TRAIT_CONSTRUCTOR
            || self.syms.flags.get(&sym).is_none_or(|fl| fl.is(f::PARAM) || fl.is(f::PARAM_ACCESSOR))
    }

    /// Whether `prefix` is privileged for private members of class `owner` (`is_privileged_this`).
    pub fn is_privileged_prefix(&mut self, prefix: TypeId, owner: SymbolId) -> bool {
        is_privileged_this(self.u, prefix, owner)
    }
}

/// Determines whether `prefix` is the `this` of class `owner` or the object whose class it is
/// (dotty's `isAccessPrivilegedThisType`).
pub fn is_privileged_this(u: &mut Universe, prefix: TypeId, owner: SymbolId) -> bool {
    match *u.ty(prefix) {
        Type::This(c) => u.class_symbol(c) == Some(owner),
        Type::Sym(_, s) => u.is_module(s) && u.module_class(s) == Some(owner),
        _ => false,
    }
}
