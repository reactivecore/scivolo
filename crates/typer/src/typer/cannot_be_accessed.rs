// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Selections of a private constructor or of a member from where it is not accessible (dotty's
//! `CannotBeAccessed`, E173).

use super::Typer;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::{NodeId, TName};
use syntax::diag::Message;
use tasty::tags::{FINAL, PRIVATE, PROTECTED};
use tasty::{Kind, SymbolId, TypeId};

/// How dotty shows the class of the top-level definitions of the empty package.
const TOP_LEVEL_OF_EMPTY: &str = "the top-level definitions in package <empty>";

/// How dotty starts to show the class of the top-level definitions of a package.
const TOP_LEVEL_OF: &str = "the top-level definitions in package";

impl Typer<'_> {
    /// Reports `CannotBeAccessed` for selection `id` of `sym` through `prefix` in `ctx`, if `sym`
    /// is the only constructor of a class of the empty package, private but not `private[C]`, and
    /// inaccessible there, outside its subclasses: `new L(x)` of `class L private[this] (x: Long)`
    /// in object `L`. `None` for another member, where it is accessible, or from an anonymous
    /// class.
    pub fn inaccessible_constructor(
        &mut self,
        id: NodeId,
        sym: SymbolId,
        prefix: TypeId,
        ctx: Ctx,
    ) -> Option<TNodeId> {
        let s = self.u.symbol(sym);
        let class = s.owner?;
        if s.name != nme::CONSTRUCTOR || !s.flags.has(PRIVATE) || self.syms.private_within.contains_key(&sym)
        {
            return None;
        }
        let class_owner = self.u.symbol(class).owner?;
        let constructors = self.u.decls_named(class, nme::CONSTRUCTOR);
        if constructors.len() != 1 || !self.is_empty_package(class_owner) || self.is_trait_or_object(class) {
            return None;
        }
        if self.u.class_symbol(prefix) != Some(class) || self.is_selectable(sym, prefix, ctx) {
            return None;
        }
        if self.enclosing_sub_class(sym, ctx).is_some_and(|sub| sub != class) {
            return None;
        }

        let name = self.u.symbol(class).name.clone();
        let from = self.enclosing_class(ctx.owner)?;
        let from = self.shown_from(from)?;
        let pre = self.u.show_user(prefix);
        Some(self.error(id, super::errors::private_constructor(&name, &pre, &from)))
    }

    /// `cannot_be_accessed`, else refused as an inaccessible member.
    pub fn inaccessible_select(
        &mut self,
        id: NodeId,
        qual: (TNodeId, TypeId),
        name: TName,
        syms: &[SymbolId],
        ctx: Ctx,
    ) -> TNodeId {
        let error = self.cannot_be_accessed(id, qual, name, syms, ctx);
        error.unwrap_or_else(|| self.unsupported(id, super::access::INACCESSIBLE_MEMBER))
    }

    /// `CannotBeAccessed` for selection `id` of `name` from `qual` of type `prefix` in `ctx`,
    /// whose members `syms` are inaccessible there: `B.p` of `object B { private val p = 1 }`.
    /// `None` for overloaded members, a member or class the unit does not define, a type
    /// selected from an unstable path, where the path to the selection is not certain, or
    /// where dotty's message would tell two names apart.
    fn cannot_be_accessed(
        &mut self,
        id: NodeId,
        (qual, prefix): (TNodeId, TypeId),
        name: TName,
        syms: &[SymbolId],
        ctx: Ctx,
    ) -> Option<TNodeId> {
        let &[sym] = syms else { return None };
        if name.is_type && !self.is_stable_path(qual) || !self.certain_path(id, ctx, false) {
            return None;
        }
        let message = self.cannot_be_accessed_message(sym, prefix, ctx)?;
        Some(self.error(id, message))
    }

    /// Builds dotty's `CannotBeAccessed` for `sym`, inaccessible through `prefix` in `ctx`; `None`
    /// for a member or class the unit does not define, from an anonymous class, or where dotty's
    /// message would tell two names apart.
    pub fn cannot_be_accessed_message(&mut self, sym: SymbolId, prefix: TypeId, ctx: Ctx) -> Option<Message> {
        let owner = self.u.symbol(sym).owner?;
        if !self.syms.is_script(sym) || !self.syms.is_script(owner) || !self.u.is_class(owner) {
            return None;
        }

        let name = self.u.symbol(sym).name.clone();
        let pre = self.found_text(prefix)?;
        if pre.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == name) {
            return None;
        }
        let described = self.syms.described(self.u, sym);
        let widened = self.u.widen(prefix);
        let what = match self.u.class_symbol(widened) == Some(owner) {
            true => described.clone(),
            false => self.shown_located(sym)?,
        };
        let from = self.enclosing_class(ctx.owner)?;
        let from = self.shown_from(from)?;
        let why = self.why_inaccessible(sym, &described, ctx)?;
        Some(super::errors::cannot_be_accessed(&what, &pre, &from, &why))
    }

    /// Why `sym`, shown as `described`, is inaccessible from `ctx`, as dotty's
    /// `CannotBeAccessed` tells: `private[A] value x can only be accessed from class A`.
    fn why_inaccessible(&mut self, sym: SymbolId, described: &str, ctx: Ctx) -> Option<String> {
        let protected = self.u.symbol(sym).flags.has(PROTECTED);
        let within = self.u.access_qualifier(sym);
        let owner = match self.enclosing_sub_class(sym, ctx) {
            Some(sub) => sub,
            None => self.u.symbol(sym).owner?,
        };
        let is_final = self.u.is_module_class(owner) || self.u.symbol(owner).flags.has(FINAL);
        let location = match (protected, within) {
            (true, Some(w)) if w != owner && is_final => self.shown_located(w)?,
            (true, Some(w)) if w != owner => {
                format!(
                    "{}, or {} or one of its subclasses",
                    self.shown_located(w)?,
                    self.shown_located(owner)?
                )
            }
            (true, _) if is_final => self.shown_located(owner)?,
            (true, _) => format!("{} or one of its subclasses", self.shown_located(owner)?),
            (false, w) => self.shown_located(w.unwrap_or(owner))?,
        };
        let modifier = if protected { "protected" } else { "private" };
        let within = match within {
            Some(w) => format!("[{}]", self.u.symbol(w).name.trim_end_matches('$')),
            None => String::new(),
        };
        Some(format!("\n  {modifier}{within} {described} can only be accessed from {location}."))
    }

    /// Class or package `s` with its owner, as dotty's `showLocated`: `class A in package foo`,
    /// `object O in class C`, without a REPL wrapper object; `None` for a class the unit does not
    /// define.
    fn shown_located(&mut self, s: SymbolId) -> Option<String> {
        let shown = self.shown_symbol(s)?;
        let mut owner = self.u.symbol(s).owner?;
        if self.u.is_package_object(owner) {
            owner = self.u.symbol(owner).owner?;
        }
        let owner_name = &self.u.symbol(owner).name;
        let anonymous = owner_name.contains('$') && !self.u.is_module_class(owner);
        let wrapper = owner_name.contains(nme::REPL_SESSION_LINE);
        if self.is_empty_package(owner) || anonymous || wrapper || self.u.symbol(owner).kind.is_term() {
            return Some(shown);
        }
        Some(format!("{shown} in {}", self.shown_symbol(owner)?))
    }

    /// Symbol `s` by kind and name as dotty shows it, a package by its full name; `None` for a
    /// class the unit does not define.
    fn shown_symbol(&mut self, s: SymbolId) -> Option<String> {
        if self.u.symbol(s).kind == Kind::Package {
            return Some(format!("package {}", self.u.full_name(s)));
        }
        self.syms.is_script(s).then(|| self.syms.described(self.u, s))
    }

    /// Class `c` as dotty shows where an access is from: `object Q`, `the top-level definitions
    /// in package <empty>`, `object rs$line$3`; `None` for an anonymous class or the top-level
    /// definitions of a nested package.
    pub fn shown_from(&self, c: SymbolId) -> Option<String> {
        let owner = self.u.symbol(c).owner?;
        if self.u.is_package_object(c) {
            if self.is_empty_package(owner) {
                return Some(TOP_LEVEL_OF_EMPTY.to_owned());
            }
            let outer = self.u.symbol(owner).owner?;
            let name = &self.u.symbol(owner).name;
            return self.is_empty_package(outer).then(|| format!("{TOP_LEVEL_OF} {name}"));
        }
        let name = &self.u.symbol(c).name;
        let name = if self.u.is_module_class(c) { name.strip_suffix('$').unwrap_or(name) } else { name };
        (!name.contains('$') || name.starts_with(nme::REPL_SESSION_LINE)).then(|| self.shown_class(c))
    }

    /// Whether class `c` is a trait or an object's class.
    fn is_trait_or_object(&self, c: SymbolId) -> bool {
        self.u.is_trait(c) || self.u.is_module_class(c)
    }
}
