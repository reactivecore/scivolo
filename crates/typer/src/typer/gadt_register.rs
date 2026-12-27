// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//   compiler/src/dotty/tools/dotc/core/GadtConstraint.scala
//! Registering the type parameters a method body knows and a case may narrow in the GADT
//! constraint.

use super::gadt_cases::Gadt;
use crate::ctx::Ctx;
use tasty::{Kind, Registered, SymbolId, Universe};

impl Gadt {
    /// Lists the type parameters of the polymorphic function value method `m` is the body of,
    /// then those of `m` itself, none for a constructor.
    pub fn method_params(&self, u: &Universe, m: SymbolId) -> Vec<SymbolId> {
        let site = u.symbol(m).owner;
        let polys = site.and_then(|s| self.poly_owners.get(&s)).into_iter().flatten();
        let mut params: Vec<SymbolId> = polys.flat_map(|&p| u.type_params(p)).collect();
        if !u.is_constructor(m) {
            params.extend(u.type_params(m));
        }
        params
    }

    /// Registers in the GADT constraint the type parameters a case at `ctx` may narrow that are
    /// not yet registered, in dotty's order: per enclosing method from the outermost, the type
    /// parameters of the classes between it and the next enclosing method from the outermost,
    /// unless its result type is inferred, then those of a polymorphic function value it is the
    /// body of, then its own; each method's at its nesting depth (dotty's `addToConstraint` in
    /// `typedDefDef`). Gives the level of the case, below every method.
    pub fn register(&self, u: &mut Universe, ctx: Ctx) -> u32 {
        let mut chain = Vec::new();
        let mut owner = Some(ctx.owner);
        while let Some(o) = owner {
            chain.push(o);
            owner = u.symbol(o).owner;
        }
        let (mut classes, mut level) = (Vec::new(), 0);
        for &o in chain.iter().rev() {
            match u.symbol(o).kind {
                Kind::Class => classes.push(o),
                Kind::Def => {
                    let mut params: Vec<SymbolId> = Vec::new();
                    for c in classes.drain(..).filter(|_| !self.inferred.contains(&o)) {
                        params.extend(u.type_params(c));
                    }
                    params.extend(self.method_params(u, o));
                    self.register_params(u, &params, level, ctx);
                    level += 1;
                }
                _ => {}
            }
        }
        level
    }

    /// Registers pattern-bound types `syms` one by one at the case's `level` (dotty's
    /// `newPatternBoundSymbol` with `addToGadt`).
    pub fn register_bound(&self, u: &mut Universe, syms: &[SymbolId], level: u32) {
        for &sym in syms {
            let info = u.info(sym);
            let Some((lo, hi)) = u.bounds(info).filter(|_| !u.gadt().contains(sym)) else { continue };
            u.gadt_register(&[Registered { sym, lo, hi }], level);
        }
    }

    /// Registers those of `params` a case at `ctx` may narrow and that are not registered yet,
    /// all at once, at `level`.
    fn register_params(&self, u: &mut Universe, params: &[SymbolId], level: u32, ctx: Ctx) {
        let mut registered = Vec::new();
        for &p in params {
            if u.gadt().contains(p) || !self.is_symbol(u, p, ctx) {
                continue;
            }
            let info = u.info(p);
            let Some((lo, hi)) = u.bounds(info) else { continue };
            registered.push(Registered { sym: p, lo, hi });
        }
        u.gadt_register(&registered, level);
    }
}
