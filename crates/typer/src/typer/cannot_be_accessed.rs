// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! Selections of a private constructor or of a member from where it is not accessible (dotty's
//! `CannotBeAccessed`, E173).

use super::Typer;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use names::nme;
use syntax::ast::{NodeId, TName, Tree};
use syntax::diag::Message;
use tasty::tags::{FINAL, PRIVATE, PROTECTED};
use tasty::{Kind, SymbolId, Type, TypeId};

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

    /// Reports `CannotBeAccessed` for selection `id` of `name` from `qual` of type `prefix` in
    /// `ctx`, whose members `syms` are inaccessible there: `B.p` of `object B { private val p = 1
    /// }`. Refuses a type selected from an unstable path, the constructor of a parent or of an
    /// applied constructor type (`News::unchecked`), and after a refusal (`after_refusal`).
    pub fn inaccessible_select(
        &mut self,
        id: NodeId,
        (qual, prefix): (TNodeId, TypeId),
        name: TName,
        syms: &[SymbolId],
        ctx: Ctx,
    ) -> TNodeId {
        let unchecked_new = matches!(*self.ast.tree(id), Tree::Select { qualifier, .. } if self.news.unchecked.contains(&qualifier));
        if name.is_type && !self.is_stable_path(qual) || unchecked_new || self.after_refusal() {
            return self.unsupported(id, super::access::INACCESSIBLE_MEMBER);
        }
        let text = self.text(name.name).to_owned();
        let message = self.inaccessible_message(syms, &text, prefix, ctx);
        self.error(id, message)
    }

    /// Builds dotty's `CannotBeAccessed` for `sym`, inaccessible through `prefix` in `ctx`.
    pub fn cannot_be_accessed_message(&mut self, sym: SymbolId, prefix: TypeId, ctx: Ctx) -> Message {
        let name = self.u.symbol(sym).name.clone();
        self.inaccessible_message(&[sym], &name, prefix, ctx)
    }

    /// `CannotBeAccessed` for `alts`, the members `name` of `prefix`, inaccessible in `ctx`.
    fn inaccessible_message(&mut self, alts: &[SymbolId], name: &str, prefix: TypeId, ctx: Ctx) -> Message {
        let widened = self.u.widen(prefix);
        let site = match *self.u.ty(widened) {
            Type::Package(p) => Some(p),
            _ => self.u.class_symbol(widened),
        };
        let what_cannot = match alts {
            [] => format!("{name} cannot"),
            &[sym] if self.u.symbol(sym).owner == site => {
                format!("{} cannot", self.syms.described(self.u, sym))
            }
            &[sym] => format!("{} cannot", self.shown_located(sym)),
            _ => format!("none of the overloaded alternatives named {name} can"),
        };
        let pre = self.found_text(prefix).unwrap_or_else(|| self.u.show_user(prefix));
        let from = self.enclosing_class(ctx.owner).map(|c| self.access_site(c));
        let why: String = alts.iter().map(|&alt| self.why_inaccessible(alt, ctx)).collect();
        super::errors::cannot_be_accessed(&what_cannot, &pre, from.as_deref(), &why)
    }

    /// Class `c` as dotty shows where an access is from, an anonymous class by its parents:
    /// `anonymous class Object {...}`.
    fn access_site(&mut self, c: SymbolId) -> String {
        if let Some(shown) = self.shown_from(c) {
            return shown;
        }
        if !self.u.symbol(c).name.starts_with(nme::ANON_CLASS) {
            return self.shown_class(c);
        }
        let parents: Vec<String> = self.u.parents(c).into_iter().map(|p| self.u.show_user(p)).collect();
        format!("anonymous class {} {{...}}", parents.join(" with "))
    }

    /// Why `sym` is inaccessible from `ctx`, as dotty's `CannotBeAccessed` tells: `private[A]
    /// value x can only be accessed from class A`.
    fn why_inaccessible(&mut self, sym: SymbolId, ctx: Ctx) -> String {
        let described = self.syms.described(self.u, sym);
        let protected = self.u.symbol(sym).flags.has(PROTECTED);
        let within = self.u.access_qualifier(sym);
        let Some(owner) = self.enclosing_sub_class(sym, ctx).or(self.u.symbol(sym).owner) else {
            return String::new();
        };
        let is_final = self.u.is_module_class(owner) || self.u.symbol(owner).flags.has(FINAL);
        let location = match (protected, within) {
            (true, Some(w)) if w != owner && is_final => self.shown_located(w),
            (true, Some(w)) if w != owner => {
                format!(
                    "{}, or {} or one of its subclasses",
                    self.shown_located(w),
                    self.shown_located(owner)
                )
            }
            (true, _) if is_final => self.shown_located(owner),
            (true, _) => format!("{} or one of its subclasses", self.shown_located(owner)),
            (false, w) => self.shown_located(w.unwrap_or(owner)),
        };
        let modifier = if protected { "protected" } else { "private" };
        let within = match within {
            Some(w) => format!("[{}]", self.u.symbol(w).name.trim_end_matches('$')),
            None => String::new(),
        };
        format!("\n  {modifier}{within} {described} can only be accessed from {location}.")
    }

    /// Class or package `s` with its owner, as dotty's `showLocated`: `class A in package foo`,
    /// `object O in class C`, without a REPL wrapper object.
    fn shown_located(&mut self, s: SymbolId) -> String {
        let shown = self.shown_symbol(s);
        let Some(mut owner) = self.u.symbol(s).owner else { return shown };
        if self.u.is_package_object(owner)
            && let Some(o) = self.u.symbol(owner).owner
        {
            owner = o;
        }
        let owner_name = &self.u.symbol(owner).name;
        let anonymous = owner_name.contains('$') && !self.u.is_module_class(owner);
        let wrapper = owner_name.contains(nme::REPL_SESSION_LINE);
        if self.is_empty_package(owner) || anonymous || wrapper || self.u.symbol(owner).kind.is_term() {
            return shown;
        }
        format!("{shown} in {}", self.shown_symbol(owner))
    }

    /// Symbol `s` by kind and name as dotty shows it, a package by its full name.
    fn shown_symbol(&mut self, s: SymbolId) -> String {
        match self.u.symbol(s).kind {
            Kind::Package => format!("package {}", self.u.full_name(s)),
            _ => self.syms.described(self.u, s),
        }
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
