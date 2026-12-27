// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//   compiler/src/dotty/tools/dotc/typer/Namer.scala
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//! How the bounds of the type parameters around a method body relate other types, `L <: In` for
//! `M >: L <: In`: known while the body is typed and hidden from the checks dotty runs elsewhere.

use super::Typer;
use super::gadt_cases::Gadt;
use super::implicits::candidates::Candidate;
use crate::ctx::Ctx;
use tasty::{ANY, Kind, Mark, NOTHING, SymbolId, Universe};

impl Typer<'_> {
    /// Runs `f` as the typing of the body of the method or closure that owns `ctx`, with the
    /// type parameters around it in the GADT constraint, as `In`, `L` and `M` of
    /// `def f[In, L, M >: L <: In](l: L): In = l`, and drops what it knows after it. A body that
    /// gives the method its result type, `inferred`, does not know the class's type parameters.
    /// Registers nothing where no bounds relate other types (dotty's `addToConstraint` in
    /// `typedDefDef` and `prepareRhsCtx`).
    pub fn in_method_body<R>(&mut self, ctx: Ctx, inferred: bool, f: impl FnOnce(&mut Self) -> R) -> R {
        if inferred {
            self.gadt.inferred.insert(ctx.owner);
        }
        if !self.gadt.body_relates_types(self.u, ctx.owner) {
            return f(self);
        }

        let mark = self.gadt.enter(self.u);
        self.gadt.open_at(self.u, ctx.level, Some(ctx.owner));
        self.gadt.register(self.u, ctx);
        let result = f(self);
        self.gadt.leave(self.u, mark);
        result
    }

    /// Runs `f`, a check dotty makes after typing, without what the method bodies around it know,
    /// unless a case narrowed a bound.
    pub fn without_body_relations<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        match self.u.gadt().is_empty() || self.u.gadt().is_narrowing() {
            true => f(self),
            false => self.hiding_gadt_after(Mark(0), f),
        }
    }

    /// Tells whether `fits` holds for implicit `c` only by what the search knows and the scope of
    /// `c` does not: such an implicit is not eligible.
    ///
    /// - One of the implicit scope of a type is compared without any method body or case, as
    ///   `Sh[Int] <: Sh[X]` of a given in `object Sh` after `case WI` made `X` equal to `Int`
    ///   (dotty's `OfTypeImplicits.eligible`, which compares in the context of the run).
    /// - One of the context is compared without the method bodies it is not defined in, as
    ///   `Box[L] <: Box[In]` of the parameter `b` of
    ///   `def f[In, L, M >: L <: In](using b: Box[L]): Box[In] = summon`, but with everything the
    ///   search knows once a case narrowed a bound (dotty's `ContextualImplicits.eligible`, which
    ///   compares in the context of the implicits, and `uncachedEligible`).
    pub fn fits_by_unseen_relations(&mut self, c: Candidate, fits: impl Fn(&mut Self) -> bool) -> bool {
        if self.u.gadt().is_empty() {
            return false;
        }
        let unseen = |b: SymbolId| !is_inside_body(self.u, c.sym, b);
        let first = match c.of_type {
            true => Some(Mark(0)),
            false if self.u.gadt().is_narrowing() => None,
            false => self.gadt.open.iter().find(|o| o.body.is_some_and(unseen)).map(|o| o.mark),
        };
        first.is_some_and(|mark| fits(self) && !self.hiding_gadt_after(mark, fits))
    }

    /// Runs `f` with the GADT constraint as it was at `mark`.
    fn hiding_gadt_after<R>(&mut self, mark: Mark, f: impl FnOnce(&mut Self) -> R) -> R {
        self.gadt.hidden.push(self.u.gadt().clone());
        self.u.gadt_mut().rollback(mark);
        let result = f(self);
        if let Some(whole) = self.gadt.hidden.pop() {
            *self.u.gadt_mut() = whole;
        }
        result
    }
}

impl Gadt {
    /// Tells whether a type parameter the body of method `owner` adds to those known around it
    /// is bounded on both sides. Only then do the bounds relate types a comparison does not
    /// relate by following their declared bounds from either end.
    fn body_relates_types(&self, u: &mut Universe, owner: SymbolId) -> bool {
        let mut params = self.method_params(u, owner);
        let mut around = u.symbol(owner).owner;
        while let Some(o) = around.filter(|&o| u.symbol(o).kind != Kind::Def) {
            if u.is_class(o) && !self.inferred.contains(&owner) {
                params.extend(u.type_params(o));
            }
            around = u.symbol(o).owner;
        }
        params.into_iter().any(|p| {
            let info = u.info(p);
            u.bounds(info).is_some_and(|(lo, hi)| lo != NOTHING && hi != ANY)
        })
    }
}

/// Tells whether `s` is defined in the body of method `body`, not as its parameter.
fn is_inside_body(u: &Universe, s: SymbolId, body: SymbolId) -> bool {
    if u.symbol(s).kind == Kind::Param && u.symbol(s).owner == Some(body) {
        return false;
    }
    std::iter::successors(u.symbol(s).owner, |&o| u.symbol(o).owner).any(|o| o == body)
}
