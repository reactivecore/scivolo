// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//! The type member of an intersection both sides declare (dotty's `mergeSingleDenot`).

use super::Typer;
use super::overrides::clauses::split_bounds;
use crate::ctx::Ctx;
use tasty::{Kind, SymbolId, TypeId};

impl Typer<'_> {
    /// Determines which of type members `a` and `b` of intersection `site`, neither a class, a
    /// reference to the name selects (dotty's `mergeSingleDenot`): the one accessible in `ctx` if
    /// the other is not, else by `symScore` the one whose bounds lie within the other's, as both
    /// `type Q <: Quotes` of a trait and of its self type, else by `symScore` the symbol of the
    /// joint member, whose bounds `overriding_bounds` meets (`type A` of `Box & Other` with
    /// `type A <: Runnable` in `Box` and `type A <: AutoCloseable` in `Other`); `None` for a
    /// class, aliases of different types or an alias outside the other's bounds.
    pub fn merged_type_member(
        &mut self,
        site: TypeId,
        (a, b): (SymbolId, SymbolId),
        ctx: Option<Ctx>,
    ) -> Option<SymbolId> {
        if [a, b].iter().any(|&s| self.u.symbol(s).kind != Kind::Type)
            || self.u.conflicting_aliases((site, a), (site, b))
        {
            return None;
        }
        self.complete(a);
        self.complete(b);

        if let Some(ctx) = ctx {
            let (hidden_a, hidden_b) = (!self.is_accessible(a, ctx), !self.is_accessible(b, ctx));
            if hidden_a != hidden_b {
                return Some(if hidden_a { b } else { a });
            }
        }

        let score = self.sym_score(site, a, b);
        let (ia, ib) = (self.u.member_info(site, a), self.u.member_info(site, b));
        if score <= 0 && self.bounds_within(ib, ia) {
            return Some(b);
        }
        if score >= 0 && self.bounds_within(ia, ib) {
            return Some(a);
        }
        Some(if score >= 0 { a } else { b })
    }

    /// Whether type member info `inner` has bounds within those of `outer`.
    fn bounds_within(&mut self, inner: TypeId, outer: TypeId) -> bool {
        let (Some((lo_i, hi_i)), Some((lo_o, hi_o))) = (split_bounds(self, inner), split_bounds(self, outer))
        else {
            return false;
        };
        self.conforms(lo_o, lo_i) && self.conforms(hi_i, hi_o)
    }
}
