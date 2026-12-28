// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/NamerOps.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala

use super::Typer;
use crate::ctx::Ctx;
use tasty::tags::OBJECT;
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Finds the class with constructor proxies that term name `text` stands for where no value has
    /// that name, also one exported or, as `Exception`, aliased by the package it is seen in; with
    /// its prefix.
    pub fn proxied_class(&mut self, text: &str, ctx: Ctx) -> Option<(Option<TypeId>, SymbolId)> {
        let found = self.find_ref(text, true, ctx).ok()??;
        let &s = found.syms.first()?;
        let class = match self.u.symbol(s).kind == Kind::Type {
            true if !self.is_exported_class(s) => {
                self.package_class_alias(s).map(|c| (None, c)).or_else(|| self.proxy_class(text, ctx))
            }
            _ if !self.needs_constructor_proxies(s) && !self.is_exported_class(s) => {
                self.proxy_class(text, ctx)
            }
            _ => Some((found.prefix, s)),
        };
        class.filter(|&(_, c)| self.needs_constructor_proxies(c) || self.is_exported_class(c))
    }

    /// The class of a package without a companion object that type alias `s`, a class member,
    /// of the same name, stands for, such as `java.lang.Exception` for `scala.Exception`.
    fn package_class_alias(&mut self, s: SymbolId) -> Option<SymbolId> {
        let alias_owner = self.u.symbol(s).owner?;
        if self.u.symbol(alias_owner).kind != Kind::Class {
            return None;
        }
        let tpe = self.u.intern_type(Type::Sym(None, s));
        let dealiased = self.u.dealias(tpe);
        if !matches!(self.u.ty(dealiased), Type::Sym(..) | Type::TypeRef(..)) {
            return None;
        }
        let c = self.u.class_symbol(dealiased)?;
        let owner = self.u.symbol(c).owner?;
        if self.u.symbol(c).kind != Kind::Class || self.u.symbol(owner).kind != Kind::Package {
            return None;
        }
        let name = self.u.symbol(c).name.clone();
        if name != self.u.symbol(s).name {
            return None;
        }
        let decls = self.u.decls_named(owner, &name);
        let companion = decls.iter().any(|&d| self.u.symbol(d).flags.has(OBJECT));
        (!companion).then_some(c)
    }
}
