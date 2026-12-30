// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeMapWithImplicits.scala
//   compiler/src/dotty/tools/dotc/core/Contexts.scala
//! The contexts of dotty's inlining phase, made from those of the typer.

use super::Typer;
use super::idents::Found;
use crate::ctx::{Ctx, Level, LevelId};
use tasty::{Kind, SymbolId};

impl Typer<'_> {
    /// Makes the context that dotty's inlining phase has where the typer's is `ctx`, for the code
    /// of a `typeChecks` in a non-transparent inline method (`TreeMapWithImplicits`): the members
    /// of the classes and packages around and the imports are visible, but of the parameters,
    /// local definitions and pattern variables only the givens and implicits, and of a class's
    /// parent calls its parameters; the arguments of `this(...)` see the members of the class, as
    /// the rest of the constructor does. There are no facts about nulls, and each class's level is
    /// one of `ScopeLevels::plain_classes`.
    pub fn inlining_phase_ctx(&mut self, ctx: Ctx) -> Ctx {
        let mut inside = Vec::new();
        let mut level = Some(ctx.level);
        while let Some(l) = level.filter(|&l| !self.is_of_package(l)) {
            let l = self.scope_levels.this_call_bodies.get(&l).copied().unwrap_or(l);
            inside.push(l);
            level = self.levels.outer(l);
        }

        for l in inside.into_iter().rev() {
            let (kept, class) = match self.levels.get(l) {
                Level::Scope(entries) => {
                    let seen = entries.iter().filter(|e| self.is_seen_after_typer(e.1));
                    (Level::Scope(seen.cloned().collect()), false)
                }
                &Level::Members(owner) => (Level::Members(owner), true),
                &Level::Import(i) => (Level::Import(i), false),
            };
            let new = self.levels.push(level, kept);
            if class {
                self.scope_levels.plain_classes.insert(new);
            }
            level = Some(new);
        }
        Ctx { level: level.unwrap_or(ctx.level), nulls: None, ..ctx }
    }

    /// Determines whether level `l` is that of a package's members.
    fn is_of_package(&self, l: LevelId) -> bool {
        matches!(*self.levels.get(l), Level::Members(o) if self.u.symbol(o).kind == Kind::Package)
    }

    /// Determines whether `s`, entered in a scope, is entered in dotty's contexts after the typer: a
    /// given or implicit term, or a class's parameter in the scope of its parent calls.
    fn is_seen_after_typer(&self, s: SymbolId) -> bool {
        let sym = self.u.symbol(s);
        sym.is_implicit() || sym.owner.is_some_and(|o| self.u.is_class(o))
    }

    /// Determines whether class level `l` sees the name and the type of its class's self.
    pub fn sees_self(&self, l: LevelId) -> bool {
        !self.scope_levels.plain_classes.contains(&l)
    }

    /// Determines what class or package level `l` of `owner` sees of `found`, members of its `this`:
    /// without `sees_self`, not those only its self type has.
    pub fn seen_members(&mut self, l: LevelId, owner: SymbolId, mut found: Found) -> Option<Found> {
        if !self.sees_self(l) {
            found.syms.retain(|&s| match self.u.symbol(s).owner {
                Some(o) => self.u.derives_from(owner, o),
                None => true,
            });
        }
        (!found.syms.is_empty()).then_some(found)
    }
}
