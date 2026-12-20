// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/OverridingPairs.scala
//! dotty's `OverridingPairs.Cursor` as `Bridges` uses it.

use super::getters::is_param_accessor;
use super::mixin::{is_jdk, javalib_only_bases};
use crate::Lower;
use crate::symbols::has;
use rustc_hash::FxHashSet;
use tasty::tags::{ERASED, INLINE, PRIVATE};
use tasty::{Kind, SymbolId, TypeId};

/// The pairs of a member of `class` and a member it overrides, in the order dotty's
/// `OverridingPairs.Cursor` yields them for `Bridges`: candidates by name, concrete ones before
/// deferred ones, each from `class` to its last base class but javalib's own in declaration
/// order; a member once
/// overridden overrides nothing; pairs the superclass has too are left out, but those of two JDK
/// classes.
pub fn overriding_pairs(
    l: &mut Lower,
    class: SymbolId,
    deferred: &FxHashSet<SymbolId>,
) -> Vec<(SymbolId, SymbolId)> {
    let hidden = javalib_only_bases(l, class);
    let mut bases = l.u.linearization(class);
    bases.retain(|b| !hidden.contains(b));
    let site = l.u.this_type(class);
    let superclass = bases[1..].iter().copied().find(|&b| l.u.is_class(b) && !l.u.is_trait(b));
    let inherited = superclass.map(|s| l.u.linearization(s)).unwrap_or_default();
    let super_site = superclass.map(|s| l.u.this_type(s));
    let mut candidates = Vec::new();
    for abstract_ in [false, true] {
        for &base in &bases {
            for d in l.u.decls(base).unwrap_or_default() {
                if is_member(l, d) && !l.bridges.contains(&d) && is_deferred(l, deferred, d) == abstract_ {
                    candidates.push(d);
                }
            }
        }
    }
    let mut visited = FxHashSet::default();
    let mut pairs = Vec::new();
    for (i, &overriding) in candidates.iter().enumerate() {
        if visited.contains(&overriding) {
            continue;
        }
        let name = l.u.symbol(overriding).name.clone();
        for &overridden in &candidates[i + 1..] {
            let owners = (l.u.symbol(overriding).owner, l.u.symbol(overridden).owner);
            if l.u.symbol(overridden).name != name || owners.0 == owners.1 {
                continue;
            }
            if !matching(l, site, overriding, overridden) {
                continue;
            }
            visited.insert(overridden);
            let in_superclass = |o: Option<SymbolId>| o.is_some_and(|o| inherited.contains(&o));
            let java_class =
                |l: &Lower, o: Option<SymbolId>| o.is_some_and(|o| is_jdk(l, o) && !l.u.is_trait(o));
            let handled = in_superclass(owners.0)
                && in_superclass(owners.1)
                && !(java_class(l, owners.0) && java_class(l, owners.1))
                && super_site.is_some_and(|s| matching(l, s, overriding, overridden));
            if !handled {
                pairs.push((overriding, overridden));
            }
        }
    }
    pairs
}

/// Whether `a` overrides `b` as members of `site`: neither takes parameters, or both are methods
/// whose parameters match, of their types before `ContextFunctionResults`.
pub fn matching(l: &mut Lower, site: TypeId, a: SymbolId, b: SymbolId) -> bool {
    let before: Vec<(SymbolId, TypeId, TypeId)> =
        [a, b].iter().filter_map(|&s| l.context_results.get(&s).map(|&(t, _)| (s, l.u.info(s), t))).collect();
    before.iter().for_each(|&(s, _, t)| l.u.set_info(s, t));
    let matched = matching_now(l, site, a, b);
    before.into_iter().for_each(|(s, now, _)| l.u.set_info(s, now));
    matched
}

fn matching_now(l: &mut Lower, site: TypeId, a: SymbolId, b: SymbolId) -> bool {
    let methods = l.u.symbol(a).kind == Kind::Def && l.u.symbol(b).kind == Kind::Def;
    let clauses = |l: &mut Lower, s| {
        let info = l.u.info(s);
        l.u.param_clauses(info).iter().map(|(_, ps)| ps.len()).collect::<Vec<_>>()
    };
    let (ca, cb) = (clauses(l, a), clauses(l, b));
    let nullary = |c: &[usize]| c.is_empty() || c == [0];
    (nullary(&ca) && nullary(&cb)) || methods && l.u.info_matches(site, a, b)
}

/// Whether `s` is a non-private method or value a class can override, not dropped by erasure.
fn is_member(l: &Lower, s: SymbolId) -> bool {
    matches!(l.u.symbol(s).kind, Kind::Def | Kind::Val)
        && ![PRIVATE, INLINE, ERASED].iter().any(|&f| has(l.u, s, f))
        && !l.u.is_constructor(s)
}

/// Whether method `m` has no body, one of the unit's in `deferred` or the library's, and is neither
/// the setter of a class parameter, as `x_=` of `class C(var x: Int)`, nor the accessor of a local
/// trait's lazy value another method computes.
pub fn is_deferred(l: &Lower, deferred: &FxHashSet<SymbolId>, m: SymbolId) -> bool {
    let bodyless =
        deferred.contains(&m) || l.u.is_deferred(m) || l.u.symbol(m).tree.is_some() && l.u.body(m).is_none();
    bodyless && !is_param_accessor(l, m) && !l.lifted.trait_lazies.contains_key(&m)
}
