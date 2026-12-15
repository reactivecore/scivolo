// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/OverridingPairs.scala
//! dotty's "has incompatible type" check of type members the class inherits from two independent
//! base classes (`isOverridingPair` on types): their bounds must have a non-empty intersection.

use super::super::Typer;
use super::OverrideChecks;
use super::clauses::split_bounds;
use super::overriding_aliases::conforms_overridden;
use rustc_hash::{FxHashMap, FxHashSet};
use tasty::{Kind, SymbolId, Type, TypeId};

/// How many upper bounds of abstract types `arity` follows.
const MAX_BOUNDS: usize = 16;

/// How many type parameters upper bound `hi` takes: a type lambda's, those of a class referred
/// to without arguments, or those of an abstract type's upper bound (dotty's `typeParams`); none
/// for `AnyKind`, which has every kind.
fn arity(t: &mut Typer<'_>, hi: TypeId) -> Option<usize> {
    let mut hi = hi;
    for _ in 0..MAX_BOUNDS {
        if let Some(l) = t.u.lambda(hi) {
            return Some(l.params.len());
        }
        let s = match *t.u.ty(hi) {
            Type::Sym(_, s) => s,
            Type::TypeRef(..) => t.u.resolve_ref(hi)?,
            _ => return Some(0),
        };
        if s == t.u.defn().any_kind {
            return None;
        }
        if t.u.symbol(s).kind == Kind::Class {
            return Some(t.u.type_params(s).len());
        }
        t.complete(s);
        let info = t.u.info(s);
        match split_bounds(t, info) {
            Some((_, next)) if next != hi => hi = next,
            _ => return Some(0),
        }
    }
    Some(0)
}

/// For each of `parents`, whether it derives from the owner of member `m`.
fn inherited_via(t: &mut Typer<'_>, parents: &[SymbolId], m: SymbolId) -> Vec<bool> {
    let Some(owner) = t.u.symbol(m).owner else { return vec![false; parents.len()] };
    parents.iter().map(|&p| t.u.derives_from(p, owner)).collect()
}

/// Whether the owners of members `a` and `b` differ and neither derives from the other.
fn independent(t: &mut Typer<'_>, a: SymbolId, b: SymbolId) -> bool {
    let (Some(oa), Some(ob)) = (t.u.symbol(a).owner, t.u.symbol(b).owner) else { return false };
    oa != ob && !t.u.derives_from(oa, ob) && !t.u.derives_from(ob, oa)
}

impl OverrideChecks {
    /// The first two type members of the same name the class inherits from two base classes,
    /// neither deriving from the other nor both from one parent, of different kinds or whose
    /// bounds have an empty intersection, as `type Env = R` and `type Env <: AnyRef` for an
    /// unbounded `R`; the one of the nearer base class first.
    pub fn incompatible_inherited_types(&self, t: &mut Typer<'_>) -> Option<(SymbolId, SymbolId)> {
        let own: FxHashSet<String> =
            t.u.symbol(self.cls).decls.iter().map(|&d| t.u.symbol(d).name.clone()).collect();
        let mut by_name: FxHashMap<String, Vec<SymbolId>> = FxHashMap::default();
        let mut names = Vec::new();
        for &b in &self.bases {
            for &d in &t.u.symbol(b).decls {
                let s = t.u.symbol(d);
                if s.kind == Kind::Type && !s.is_private() && !own.contains(&s.name) {
                    let named = by_name.entry(s.name.clone()).or_default();
                    if named.is_empty() {
                        names.push(s.name.clone());
                    }
                    named.push(d);
                }
            }
        }
        let parents: Vec<SymbolId> =
            t.u.parents(self.cls).into_iter().filter_map(|p| t.u.class_symbol(p)).collect();
        for members in names.iter().map(|n| &by_name[n]).filter(|m| m.len() > 1) {
            let via: Vec<Vec<bool>> = members.iter().map(|&m| inherited_via(t, &parents, m)).collect();
            for (k, &a) in members.iter().enumerate() {
                for (l, &b) in members.iter().enumerate().skip(k + 1) {
                    let one_parent = via[k].iter().zip(&via[l]).any(|(&x, &y)| x && y);
                    if !one_parent && independent(t, a, b) {
                        t.complete(a);
                        t.complete(b);
                        if !self.bounds_intersect(t, a, b) {
                            return Some((a, b));
                        }
                    }
                }
            }
        }
        None
    }

    /// Whether the bounds of type members `a` and `b`, seen from the class's `this` or else from
    /// a skolem of the class (dotty's `upwardsThisType`), have a non-empty intersection: each
    /// lower bound conforms to each upper bound.
    fn bounds_intersect(&self, t: &mut Typer<'_>, a: SymbolId, b: SymbolId) -> bool {
        let this = t.u.intern_type(Type::This(self.site));
        let upwards = t.u.fresh_skolem(self.site);
        [this, upwards].into_iter().any(|prefix| {
            let bounds = |t: &mut Typer<'_>, s: SymbolId| {
                let info = t.u.own_member_info(prefix, s);
                split_bounds(t, info)
            };
            let (Some((lo1, hi1)), Some((lo2, hi2))) = (bounds(t, a), bounds(t, b)) else { return true };
            if let (Some(n1), Some(n2)) = (arity(t, hi1), arity(t, hi2))
                && n1 != n2
            {
                return false;
            }
            [(lo1, hi1), (lo1, hi2), (lo2, hi1), (lo2, hi2)]
                .into_iter()
                .all(|(lo, hi)| conforms_overridden(t, self.site, lo, hi))
        })
    }
}
