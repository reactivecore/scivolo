// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/DesugarEnums.scala
//! Type references the desugaring made to classes by their names, to enum classes by their full
//! names.

use super::Typer;
use crate::ctx::Ctx;
use names::name_kinds::TERM_FILLER;
use names::nme;
use syntax::ast::constant::Constant;
use tasty::tags::{CONTRAVARIANT, COVARIANT, ENUM};
use tasty::{Kind, SymbolId, TypeId};

impl Typer<'_> {
    /// The type of full name `full`; for an enum parent `E[...]`, the enum class applied to the
    /// bounds of its type parameters (dotty's `interpolatedEnumParent`).
    pub fn full_type(&mut self, full: &str, ctx: Ctx) -> Option<TypeId> {
        let Some((tycon, _)) = full.split_once('[') else {
            let s = self.full_class(full, ctx)?;
            return Some(crate::defn::type_ref(self.u, s));
        };
        let class = self.full_class(tycon, ctx)?;
        self.complete(class);
        let tparams = self.u.type_params(class);
        let mut args = Vec::new();
        for &p in &tparams {
            let info = self.u.info(p);
            let (lo, hi) = self.u.bounds(info)?;
            let flags = self.u.symbol(p).flags;
            let arg = match (flags.has(COVARIANT), flags.has(CONTRAVARIANT)) {
                (true, false) => lo,
                (false, true) => hi,
                _ => return None,
            };
            let mut ground = true;
            self.u.map_type(arg, &mut |u, t| {
                if let Some(s) = u.sym_of(t) {
                    ground &= !tparams.contains(&s);
                }
                None
            });
            args.push(ground.then_some(arg)?);
        }
        Some(crate::defn::applied(self.u, class, args))
    }

    /// The class of full name `full`; for an enum class the desugaring named with its local owners
    /// (`Outer._$E`), the class of its simple name visible in `ctx` if the desugaring gives it
    /// that name.
    fn full_class(&mut self, full: &str, ctx: Ctx) -> Option<SymbolId> {
        if let Some(s) = self.resolve_full_name(full, true) {
            return Some(s);
        }
        let simple = full.rsplit_once('.').map_or(full, |(_, s)| s).trim_start_matches("_$");
        self.class_named(simple, ctx).filter(|&c| self.desugared_name(c) == full)
    }

    /// The full name the desugaring gives class `c`: its owners' names, a `_$` per method or
    /// value owner, `<empty>` for a local class outside classes; the code of `typeChecks` a unit.
    fn desugared_name(&self, c: SymbolId) -> String {
        let name = &self.u.symbol(c).name;
        let mut terms = 0;
        let mut owner = self.u.symbol(c).owner;
        let prefix = loop {
            let Some(o) = owner else { break None };
            match self.u.symbol(o).kind {
                Kind::Class => break Some(self.desugared_name(o)),
                Kind::Package => {
                    let package = self.u.full_name(o);
                    break (!matches!(package.as_str(), "" | nme::EMPTY_PACKAGE)).then_some(package);
                }
                _ if self.u.symbol(o).name == nme::ANON_FUN => {}
                _ if self.u.symbol(o).name == "$typingDummy" => break None,
                _ => terms += 1,
            }
            owner = self.u.symbol(o).owner;
        };
        match (prefix, terms) {
            (None, 0) => name.clone(),
            (Some(p), 0) => format!("{p}.{name}"),
            (p, t) => format!("{}.{}{name}", p.as_deref().unwrap_or(nme::EMPTY_PACKAGE), "_$".repeat(t)),
        }
    }

    /// Gives the message prefix `text` of the error of enum lookup method `ctx.owner`
    /// (`valueOf`, `fromOrdinal`) with the enum class's full name, if the desugaring wrote another
    /// one: a local class's has a `_$` for each term owner, also for a closure, as
    /// `Outer$._$_$_$E` in a lambda in `val r` in a method (dotty's `enumClass.fullName`).
    pub fn enum_lookup_message(&mut self, text: &[u16], ctx: Ctx) -> Option<Constant> {
        let method = self.u.symbol(ctx.owner);
        if !matches!(method.name.as_str(), nme::VALUE_OF | nme::FROM_ORDINAL) {
            return None;
        }
        let module_class = method.owner.filter(|&o| self.u.is_module_class(o))?;
        let class = self.linked_class(module_class).filter(|&c| self.u.symbol(c).flags.has(ENUM))?;
        let (written, full) = (self.desugared_name(class), self.filled_full_name(class));
        if written == full {
            return None;
        }
        let text = String::from_utf16(text).ok()?;
        let rest = text.strip_prefix(&format!("enum {written} has no case with "))?;
        let message = format!("enum {full} has no case with {rest}");
        Some(Constant::String(syntax::names::to_utf16(&message).into()))
    }

    /// Determines the full name of `s`: its enclosing class's or package's, then a `_$` for each
    /// term owner in between and its name (dotty's `fullName`).
    fn filled_full_name(&self, s: SymbolId) -> String {
        let name = &self.u.symbol(s).name;
        let mut filler = String::new();
        let mut owner = self.u.symbol(s).owner;
        while let Some(o) = owner.filter(|&o| !matches!(self.u.symbol(o).kind, Kind::Class | Kind::Package)) {
            filler.push_str(TERM_FILLER);
            owner = self.u.symbol(o).owner;
        }
        let prefix = match owner {
            Some(o) if self.u.symbol(o).kind == Kind::Class => self.filled_full_name(o),
            Some(o) => self.u.full_name(o),
            None => String::new(),
        };
        match prefix.as_str() {
            "" | nme::EMPTY_PACKAGE => format!("{filler}{name}"),
            _ => format!("{prefix}.{filler}{name}"),
        }
    }

    /// The class named `name` defined in the owner of `ctx` or around it.
    pub fn class_named(&mut self, name: &str, ctx: Ctx) -> Option<SymbolId> {
        match self.find_ref(name, true, ctx) {
            Ok(Some(found)) => found.syms.into_iter().find(|&s| self.u.symbol(s).kind == Kind::Class),
            _ => None,
        }
    }
}
