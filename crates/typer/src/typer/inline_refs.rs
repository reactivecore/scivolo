// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/inlines/PrepareInlineable.scala
//! References that inlining makes outside the subset: calls the typer or the `inlining` phase
//! would expand or reject, and references from inline bodies that need inline accessors.

use super::{Pt, Refusal, Typer};
use crate::ctx::Ctx;
use tasty::SymbolId;
use tasty::tags::{ERASED, INLINE, MACRO, PRIVATE, PRIVATEqualified, PROTECTED, PROTECTEDqualified};

/// The inline operations of `scala.compiletime` that inlining expands.
const EXPANDED: [&str; 10] = [
    "asMatchable",
    names::nme::ERROR_METHOD,
    "codeOf",
    "requireConst",
    "constValue",
    "constValueOpt",
    "constValueTuple",
    "summonInline",
    "summonAll",
    "summonFrom",
];

/// `scala.compiletime.testing.typeChecks` and `typeCheckErrors`, which inlining expands.
const TYPE_CHECKS: [&str; 2] = [
    "scala.compiletime.testing.package$package$.typeChecks",
    "scala.compiletime.testing.package$package$.typeCheckErrors",
];

impl Typer<'_> {
    /// Checks a reference to `sym` from `ctx`: not to a macro or an inline `scala.compiletime`
    /// operation.
    pub fn check_inline_reference(&mut self, sym: SymbolId, ctx: Ctx) -> Result<(), Refusal> {
        let flags = self.u.symbol(sym).flags;
        if flags.has(INLINE) && flags.has(MACRO) && self.macros.is_none() {
            return Err(Refusal::gap("macro call"));
        }
        if flags.has(INLINE) && self.u.is_deferred(sym) && self.enclosing_inline(ctx.owner).is_none() {
            return Err(Refusal::gap("call of a deferred inline method"));
        }
        if !flags.has(INLINE) {
            return Ok(());
        }
        let full = self.u.full_name(sym);
        if full.starts_with("scala.compiletime.")
            && !full
                .strip_prefix("scala.compiletime.package$package$.")
                .is_some_and(|n| EXPANDED.contains(&n))
            && !TYPE_CHECKS.contains(&full.as_str())
        {
            return Err(Refusal::gap("scala.compiletime operation"));
        }
        Ok(())
    }

    /// Checks a reference to `sym` against `pt` from `ctx`: not to `erasedValue` outside an
    /// inline method, applied constructor type or erased definition unless a value of an erased
    /// class is expected.
    pub fn check_erased_reference(&mut self, sym: SymbolId, pt: Pt, ctx: Ctx) -> Result<(), Refusal> {
        if !crate::inlining::is_erased_value(self.u, sym)
            || self.enclosing_inline(ctx.owner).is_some()
            || ctx.mode.is(crate::ctx::Mode::CONSTRUCTOR_TYPE)
        {
            return Ok(());
        }
        let mut owners = std::iter::successors(Some(ctx.owner), |&o| self.u.symbol(o).owner);
        if owners.any(|o| self.u.symbol(o).flags.has(ERASED) || crate::inlining::is_erased_value(self.u, o)) {
            return Ok(());
        }
        match pt {
            Pt::Type(t) if self.derives_erased_class(t) => Ok(()),
            _ => Err(Refusal::gap("reference to an erased definition")),
        }
    }

    /// Whether a reference to `sym` from `ctx` needs an inline accessor.
    pub fn needs_inline_accessor(&mut self, sym: SymbolId, ctx: Ctx) -> bool {
        self.needs_inline_accessor_from(sym, ctx.owner)
    }

    /// Whether a reference to `sym` from `owner` is in the body of an inline method and needs an
    /// accessor there (`needs_accessor_within`).
    pub fn needs_inline_accessor_from(&mut self, sym: SymbolId, owner: SymbolId) -> bool {
        match self.enclosing_inline(owner) {
            Some(inline) => self.needs_accessor_within(sym, inline),
            None => false,
        }
    }

    /// Whether a reference to `sym` in code of member method `inline`, which is inlined or
    /// staged in a quote, needs an accessor: `sym` is not public outside `inline`, not defined in
    /// it, nor an inline method, nor a constant value, nor `@publicInBinary` (dotty's
    /// `needsAccessor`).
    pub fn needs_accessor_within(&mut self, sym: SymbolId, inline: SymbolId) -> bool {
        let (flags, kind) = (self.u.symbol(sym).flags, self.u.symbol(sym).kind);
        let restricted =
            [PRIVATE, PRIVATEqualified, PROTECTED, PROTECTEDqualified].iter().any(|&t| flags.has(t))
                || self.syms.private_within.contains_key(&sym);
        if !restricted
            || self.u.is_type_symbol(sym)
            || kind == tasty::Kind::Def && flags.has(INLINE)
            || self.u.is_annotated(sym, crate::defn::PUBLIC_IN_BINARY)
        {
            return false;
        }
        if kind == tasty::Kind::Val && !flags.has(tasty::tags::MUTABLE) {
            self.complete(sym);
            let info = self.u.info(sym);
            if matches!(self.u.ty(info), tasty::Type::Constant(..) | tasty::Type::Str(_)) {
                return false;
            }
        }
        if self.u.symbol(inline).owner.is_some_and(|o| self.u.symbol(o).kind.is_term()) {
            return false;
        }
        let mut d = self.u.symbol(sym).owner;
        while let Some(x) = d {
            if x == inline {
                return false;
            }
            d = self.u.symbol(x).owner;
        }
        true
    }

    /// The inline method `owner` is in, if any.
    pub fn enclosing_inline(&self, owner: SymbolId) -> Option<SymbolId> {
        let mut o = Some(owner);
        while let Some(s) = o {
            let sym = self.u.symbol(s);
            if sym.kind == tasty::Kind::Def && sym.flags.has(INLINE) {
                return Some(s);
            }
            o = sym.owner;
        }
        None
    }

    /// Per value parameter of method `m`, over all its clauses, whether it is inline.
    pub fn inline_params(&mut self, m: SymbolId) -> Vec<bool> {
        self.complete(m);
        let params: Vec<SymbolId> = match self.syms.param_clauses.get(&m) {
            Some(clauses) => clauses.iter().flatten().copied().collect(),
            None => self.u.symbol(m).decls.clone(),
        };
        let params = params.into_iter().filter(|&p| self.u.symbol(p).kind == tasty::Kind::Param);
        params.map(|p| self.u.symbol(p).flags.has(INLINE)).collect()
    }
}
