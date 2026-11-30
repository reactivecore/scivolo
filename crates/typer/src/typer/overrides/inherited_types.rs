// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/OverridingPairs.scala
//! dotty's "has incompatible type" check of type members the class inherits from two independent
//! base classes (`isOverridingPair` on types): their bounds must have a non-empty intersection.

use super::super::Typer;
use super::OverrideChecks;
use super::clauses::split_bounds;
use super::overriding_aliases::conforms_overridden;
use tasty::{Kind, SymbolId, Type};

impl OverrideChecks {
    /// Whether the class inherits type members of the same name from two base classes, neither
    /// deriving from the other nor both from one parent, whose bounds have an empty intersection,
    /// as `type Env = R` and `type Env <: AnyRef` for an unbounded `R`.
    pub fn incompatible_inherited_types(&self, t: &mut Typer<'_>) -> bool {
        let own: Vec<String> =
            t.u.symbol(self.cls).decls.iter().map(|&d| t.u.symbol(d).name.clone()).collect();
        let members: Vec<SymbolId> = self.bases.iter().flat_map(|&b| t.u.symbol(b).decls.clone()).collect();
        let members: Vec<SymbolId> = members
            .into_iter()
            .filter(|&d| {
                let s = t.u.symbol(d);
                s.kind == Kind::Type && !s.is_private() && !own.contains(&s.name)
            })
            .collect();
        for (k, &a) in members.iter().enumerate() {
            for &b in &members[k + 1..] {
                if t.u.symbol(a).name == t.u.symbol(b).name && self.independent(t, a, b) {
                    t.complete(a);
                    t.complete(b);
                    if !self.bounds_intersect(t, a, b) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Whether the owners of members `a` and `b` differ, neither derives from the other and no
    /// parent of the class derives from both.
    fn independent(&self, t: &mut Typer<'_>, a: SymbolId, b: SymbolId) -> bool {
        let (Some(oa), Some(ob)) = (t.u.symbol(a).owner, t.u.symbol(b).owner) else { return false };
        if oa == ob || t.u.derives_from(oa, ob) || t.u.derives_from(ob, oa) {
            return false;
        }
        let parents: Vec<SymbolId> =
            t.u.parents(self.cls).into_iter().filter_map(|p| t.u.class_symbol(p)).collect();
        !parents.iter().any(|&p| t.u.derives_from(p, oa) && t.u.derives_from(p, ob))
    }

    /// Whether the bounds of type members `a` and `b`, seen from the class's `this` or else from
    /// the class, have a non-empty intersection: each lower bound conforms to each upper bound.
    fn bounds_intersect(&self, t: &mut Typer<'_>, a: SymbolId, b: SymbolId) -> bool {
        let this = t.u.intern_type(Type::This(self.site));
        [this, self.site].into_iter().any(|prefix| {
            let bounds = |t: &mut Typer<'_>, s: SymbolId| {
                let info = t.u.own_member_info(prefix, s);
                split_bounds(t, info)
            };
            let (Some((lo1, hi1)), Some((lo2, hi2))) = (bounds(t, a), bounds(t, b)) else { return true };
            [(lo1, hi1), (lo1, hi2), (lo2, hi1), (lo2, hi2)]
                .into_iter()
                .all(|(lo, hi)| conforms_overridden(t, self.site, lo, hi))
        })
    }
}
