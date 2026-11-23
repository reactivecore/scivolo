// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala

use super::find_ref::{AMBIGUOUS_REFERENCE, Name, Prec};
use super::{Pt, Typer};
use crate::ctx::{Ctx, Level, LevelId, Mode};
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Checks term `name` against the constructor proxies of `classes`, which import level `l`
    /// supplies for it with precedence `prec` before any other binding (dotty's `findRef` and
    /// `checkNotShadowed`): without a class taking proxies, `Ok`; else `Err` names what the name
    /// refers to:
    /// - a definition of `name` outside `l` in this unit makes it ambiguous (E049), as
    ///   `object K` in `object Outer` beside `import p.K` in `object Outer.Inner`; so does an
    ///   outer import of `name` by name beside a wildcard `import p.*`;
    /// - a method, or a term with an `apply`, that an outer import supplies is shadowed by the
    ///   proxy (E177): refused;
    /// - otherwise the proxy, `new K(...)`: "constructor proxy".
    pub fn imported_proxy(
        &mut self,
        l: LevelId,
        classes: &[SymbolId],
        name: Name,
        prec: Prec,
        ctx: Ctx,
    ) -> Result<(), &'static str> {
        if !classes.iter().any(|&c| self.needs_constructor_proxies(c)) {
            return Ok(());
        }
        let outer = self.levels.outer(l);
        let named_outside =
            prec == Prec::WildImport && outer.is_some_and(|o| self.outer_named_import(o, name));
        if named_outside || self.defined_outward(outer, name, ctx) {
            return Err(AMBIGUOUS_REFERENCE);
        }
        let found = outer.map(|o| self.find_ref(name.text, false, Ctx { level: o, ..ctx }));
        match found {
            Some(Ok(Some(f))) if self.shadows_proxy(&f, ctx) => Err("constructor proxy shadowing a term"),
            Some(Ok(_) | Err("constructor proxy" | "constructor proxy of an exported class")) | None => {
                Err("constructor proxy")
            }
            Some(Err(what)) => Err(what),
        }
    }

    /// Whether a scope or class at `level` or outward, or a package in this unit, defines `name`.
    pub fn defined_outward(&mut self, mut level: Option<LevelId>, name: Name, ctx: Ctx) -> bool {
        while let Some(o) = level {
            let package =
                matches!(*self.levels.get(o), Level::Members(p) if self.u.symbol(p).kind == Kind::Package);
            let found = self.defined(o, name, ctx).and_then(|f| self.qualifying(f, o, ctx));
            if found.is_some_and(|f| !package || self.in_unit(&f.syms)) {
                return true;
            }
            level = self.levels.outer(o);
        }
        false
    }
}

/// Gives `ctx` for the lookup of a name of expected type `pt`, marked as applied where `pt`
/// is an application, where a package's constructor proxy beats an imported term.
pub fn applied_name(pt: Pt, ctx: Ctx) -> Ctx {
    match pt {
        Pt::Fun(_) | Pt::PolyFun(_) => ctx.adding(Mode::APPLIED_NAME),
        _ => ctx,
    }
}
