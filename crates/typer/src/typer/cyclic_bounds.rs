// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeErrors.scala
//! Upper bounds that are the bounded type itself through an applied alias, as of `A <: Sem[A]` with
//! `type Sem[A] = A & Plain`: dotty's `checkNonCyclic` passes them as F-bounds, and the first look
//! at the bound overflows its stack (`handleRecursive`).

use super::Typer;
use crate::ctx::Ctx;
use syntax::ast::NodeId;
use tasty::{Kind, MAX_STEPS, SymbolId, Type, TypeId};

/// The error where dotty overflows its stack on a type that leads back to itself.
pub const RECURSION_LIMIT: &str = "Recursion limit exceeded.\nMaybe there is an illegal cyclic reference?";

impl Typer<'_> {
    /// Returns `info`, the bounds that right-hand side `rhs` of the type owning `ctx` gives it, or
    /// reports at `rhs` that the upper one leads back to the type through an applied alias and
    /// returns an error type. A bound that does so as written is left to `check_non_cyclic`.
    pub fn bounds_not_cyclic(&mut self, info: TypeId, rhs: NodeId, ctx: Ctx) -> TypeId {
        let Some((_, hi)) = self.u.bounds(info) else { return info };
        if !matches!(self.u.symbol(ctx.owner).kind, Kind::Type | Kind::TypeParam)
            || !self.leads_back(ctx.owner, hi)
        {
            return info;
        }
        self.error_at(self.ast.span(rhs).focus(), RECURSION_LIMIT);
        self.u.intern_type(Type::Error)
    }

    /// Whether `bound`, a side of it, what it stands for or a bound of one leads to `sym`, through
    /// an applied alias, within `MAX_STEPS` types.
    fn leads_back(&mut self, sym: SymbolId, bound: TypeId) -> bool {
        let (mut seen, mut rest) = (Vec::new(), vec![(bound, false)]);
        for _ in 0..MAX_STEPS {
            let Some((t, through_alias)) = rest.pop() else { return false };
            if seen.contains(&(t, through_alias)) {
                continue;
            }
            seen.push((t, through_alias));
            match *self.u.ty(t) {
                Type::And(a, b) | Type::Or(a, b, _) => rest.extend([(a, through_alias), (b, through_alias)]),
                Type::Refined(p, ..) | Type::Annotated(p, _) | Type::Rec(_, p) => {
                    rest.push((p, through_alias))
                }
                Type::Sym(_, s) if s == sym => {
                    if through_alias {
                        return true;
                    }
                }
                Type::Sym(..) | Type::TypeRef(..) | Type::Applied(..) => {
                    let applied = self.u.applied(t).is_some();
                    let next = self.u.dealias_step(t);
                    if next != t {
                        rest.push((next, through_alias || applied));
                    } else if !applied && let Some(hi) = self.u.abstract_upper(t) {
                        rest.push((hi, through_alias));
                    }
                }
                _ => {}
            }
        }
        false
    }
}
