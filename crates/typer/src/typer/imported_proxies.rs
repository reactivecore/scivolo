// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala

use super::find_ref::{AMBIGUOUS_REFERENCE, Name, Prec};
use super::idents::Found;
use super::{Pt, Refusal, Typer};
use crate::ctx::{Ctx, Level, LevelId, Mode};
use tasty::{Kind, SymbolId};

/// The refusal of a name that refers to a constructor proxy, `K` of `new K(...)`.
pub const CONSTRUCTOR_PROXY: Refusal = Refusal::gap("constructor proxy");

/// The refusal of a name that refers to the constructor proxy of an exported class.
pub const EXPORTED_PROXY: Refusal = Refusal::gap("constructor proxy of an exported class");

/// The refusal of a constructor proxy that shadows a term outside (dotty's E177).
pub const SHADOWING_PROXY: Refusal = Refusal::gap("constructor proxy shadowing a term");

impl Typer<'_> {
    /// Checks term `name` against the constructor proxies of `classes`, which import level `l`
    /// supplies for it with precedence `prec` before any other binding (dotty's `findRef` and
    /// `checkNotShadowed`): without a class taking proxies, or where a definition in the package
    /// that `l` imports into beats the import, as `object K` beside `import p.*` at the top level,
    /// or an import by name in its scope does, as `import q.K` beside `import p.*`, `Ok(None)`;
    /// `Ok(Some)` is the term outside `l` the unapplied name refers to; else `Err` names what the
    /// name refers to:
    /// - a definition of `name` outside `l` in this unit makes it ambiguous (E049), as
    ///   `object K` in `object Outer` beside `import p.K` in `object Outer.Inner`; so does an
    ///   import of `name` by name in an outer scope beside a wildcard `import p.*`;
    /// - see `proxy_or_shadowed` for the others.
    pub fn imported_proxy(
        &mut self,
        l: LevelId,
        classes: &[SymbolId],
        name: Name,
        prec: Prec,
        ctx: Ctx,
    ) -> Result<Option<Found>, Refusal> {
        if !classes.iter().any(|&c| self.needs_constructor_proxies(c)) {
            return Ok(None);
        }
        let outer = self.levels.outer(l);
        let scope = self.levels.def_scope(l);
        let named = outer.filter(|_| prec == Prec::WildImport);
        let named = named.and_then(|o| self.named_import_level(o, name));
        let defined = self.defined_outward(outer, name, ctx);
        let beaten =
            defined.is_some() && defined == scope || named.is_some_and(|i| self.levels.def_scope(i) == scope);
        if beaten {
            return Ok(None);
        }
        if named.is_some() || defined.is_some() {
            return Err(AMBIGUOUS_REFERENCE);
        }
        let found = outer.map(|o| self.find_ref(name.text, false, Ctx { level: o, ..ctx }));
        self.proxy_or_shadowed(found, ctx)
    }

    /// Resolves a term name bound to a constructor proxy, given `outer`, what the name refers to
    /// outside the proxy (dotty's `checkNotShadowed`):
    /// - unapplied, as `val y = Seq` beside `class Seq(n: Int)`, it is the term outside, unless
    ///   that is a member of the empty package;
    /// - applied, a method, or a term with an `apply`, outside is shadowed by the proxy (E177):
    ///   refused;
    /// - otherwise the proxy, `new K(...)`: "constructor proxy".
    pub fn proxy_or_shadowed(
        &mut self,
        outer: Option<Result<Option<Found>, Refusal>>,
        ctx: Ctx,
    ) -> Result<Option<Found>, Refusal> {
        match outer {
            Some(Ok(Some(f))) if !ctx.mode.is(Mode::APPLIED_NAME) && !self.in_empty_package(&f) => {
                Ok(Some(f))
            }
            Some(Ok(Some(f))) if self.shadows_proxy(&f, ctx) => Err(SHADOWING_PROXY),
            Some(Ok(_) | Err(CONSTRUCTOR_PROXY | EXPORTED_PROXY)) | None => Err(CONSTRUCTOR_PROXY),
            Some(Err(what)) => Err(what),
        }
    }

    /// Whether `found` refers only to members of the empty package.
    pub fn in_empty_package(&self, found: &Found) -> bool {
        let root = self.u.root();
        found.syms.iter().all(|&s| {
            let sym = self.u.symbol(s);
            sym.owner == Some(root) && sym.kind != Kind::Package
        })
    }

    /// Finds the innermost level at `level` or outward that defines `name`: a scope, a class, or a
    /// package in this unit.
    fn defined_outward(&mut self, mut level: Option<LevelId>, name: Name, ctx: Ctx) -> Option<LevelId> {
        while let Some(o) = level {
            let package =
                matches!(*self.levels.get(o), Level::Members(p) if self.u.symbol(p).kind == Kind::Package);
            let found = self.defined(o, name, ctx).and_then(|f| self.qualifying(f, o, ctx));
            if found.is_some_and(|f| !package || self.in_unit(&f.syms)) {
                return Some(o);
            }
            level = self.levels.outer(o);
        }
        None
    }
}

/// Gives `ctx` for the lookup of a name of expected type `pt`, marked as applied where `pt`
/// is an application, where a package's constructor proxy beats an imported term.
pub fn applied_name(pt: Pt, ctx: Ctx) -> Ctx {
    match pt {
        Pt::Fun(_) | Pt::PolyFun(_) => applying(ctx),
        _ => ctx,
    }
}

/// Gives `ctx` for the lookup of the function of an application.
pub fn applying(ctx: Ctx) -> Ctx {
    ctx.adding(Mode::APPLIED_NAME)
}
