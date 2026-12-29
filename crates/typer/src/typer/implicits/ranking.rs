// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Ranking successful implicit candidates (dotty's `compare` with `preferGeneral`): by the
//! derivation of their owners and by their types, first without their implicit clauses, then
//! with them; the same member by its prefix.

use super::super::Typer;
use super::super::type_ops::TypeOps;
use super::alt_types::{alt_type, parents_of};
use super::as_good::{is_as_good, relaxed_conforms};
use super::candidates::{Candidate, implicit_members};
use crate::ctx::Ctx;
use syntax::ast::Span;
use syntax::config::SourceVersion;
use tasty::{SymbolId, Type, TypeId, Universe};

/// The candidate of `found` that ranks above all others in `ctx`.
pub fn most_specific(t: &mut Typer<'_>, found: &[Candidate], ctx: Ctx) -> Option<Candidate> {
    let mut alts: Vec<Candidate> = Vec::new();
    for &c in found {
        if !alts.contains(&c) {
            alts.push(c);
        }
    }
    if let [only] = alts[..] {
        return Some(only);
    }
    alts.iter()
        .copied()
        .find(|&c| alts.iter().filter(|&&d| d != c).all(|&d| compare(t, c, d, ctx) == Some(1)))
}

/// How candidates' types are compared (dotty's `CompareScheme` with `preferGeneral`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    /// Up to Scala 3.5, and between two old-style implicits: the more specific type wins, with
    /// arguments of contravariant parameters compared as covariant ones; a candidate whose owner
    /// derives from the other's but whose type loses ranks neither above nor below.
    Intermediate,
    /// From Scala 3.7: the more general type wins, a given beats an old-style implicit; a
    /// deriving owner wins over the type.
    New,
}

/// Compares two candidates that both fit: 1 if `a` ranks above `b`, -1 if below, 0 if neither;
/// `None` if undecided. In Scala 3.6 and 3.7-migration, where dotty warns where the two schemes
/// differ, refuses such a difference (dotty's `compareAlternatives` to `disambiguate`).
pub fn compare(t: &mut Typer<'_>, a: Candidate, b: Candidate, ctx: Ctx) -> Option<i32> {
    let (current, other) = compare_schemes(t, (a, b), ctx);
    if other.is_some_and(|other| other != current) {
        t.unsupported_at(Span::NONE, "implicit priority change between Scala 3.6 and 3.7");
        return None;
    }
    current
}

/// Compares candidate `a`, not tried yet, with `b`: as `compare`, but in Scala 3.6 and
/// 3.7-migration the better of the ranks in the two schemes (dotty's `compareAlternatives`).
pub fn compare_pending(t: &mut Typer<'_>, a: Candidate, b: Candidate, ctx: Ctx) -> Option<i32> {
    match compare_schemes(t, (a, b), ctx) {
        (Some(current), Some(other)) => other.map(|other| current.max(other)),
        (current, _) => current,
    }
}

/// Compares two candidates in the scheme of the source version and, in Scala 3.6 and
/// 3.7-migration, in the other one.
fn compare_schemes(
    t: &mut Typer<'_>,
    alts: (Candidate, Candidate),
    ctx: Ctx,
) -> (Option<i32>, Option<Option<i32>>) {
    let v = t.source_version;
    if !v.is_at_least(SourceVersion::V3_6) {
        return (compare_in(t, alts, (Scheme::Intermediate, ctx)), None);
    }
    let new = compare_in(t, alts, (Scheme::New, ctx));
    let warns = !v.is_at_least(SourceVersion::V3_7) || v == SourceVersion::V3_7.migrating_variant();
    (new, warns.then(|| compare_in(t, alts, (Scheme::Intermediate, ctx))))
}

fn compare_in(t: &mut Typer<'_>, (a, b): (Candidate, Candidate), scheme: (Scheme, Ctx)) -> Option<i32> {
    let (full_a, full_b) = (alt_type(t, a), alt_type(t, b));
    let (sa, clauses_a) = t.strip_implicit_clauses(full_a, a.sym);
    let (sb, clauses_b) = t.strip_implicit_clauses(full_b, b.sym);
    let result = compare_with_types(t, (a, sa), (b, sb), scheme)?;
    Some(match (result, clauses_a == 0, clauses_b == 0) {
        (0, true, true) => 0,
        (0, true, false) => 1,
        (0, false, true) => -1,
        (0, false, false) => compare_with_types(t, (a, full_a), (b, full_b), scheme)?,
        _ => result,
    })
}

fn compare_with_types(
    t: &mut Typer<'_>,
    (a, ta): (Candidate, TypeId),
    (b, tb): (Candidate, TypeId),
    (scheme, ctx): (Scheme, Ctx),
) -> Option<i32> {
    let owner = compare_owner(t, t.u.symbol(a.sym).owner, t.u.symbol(b.sym).owner);
    let wins_a = is_as_good(t, (a, ta), (b, tb), (scheme, ctx))?;
    let wins_b = is_as_good(t, (b, tb), (a, ta), (scheme, ctx))?;
    if wins_a
        && wins_b
        && let Some(rank) = compare_aliases(t, a, b)
    {
        return Some(rank);
    }
    let implicit = |c: Candidate| t.u.symbol(c.sym).is_old_implicit();
    let new_scheme = scheme == Scheme::New && !(implicit(a) && implicit(b));
    Some(match owner {
        1 if wins_a || !wins_b || new_scheme => 1,
        -1 if wins_b || !wins_a || new_scheme => -1,
        1 | -1 => 0,
        _ if wins_a != wins_b => i32::from(wins_a) - i32::from(wins_b),
        _ if a.sym == b.sym => compare_prefixes(&mut t.types(), a, b),
        _ => 0,
    })
}

/// Compares two candidates that refer to the same stable value, one by a method perhaps, as
/// `given a: x.type = x` and `x`: -1 if `b` is no method, else 1; `None` if they do not.
fn compare_aliases(t: &mut Typer<'_>, a: Candidate, b: Candidate) -> Option<i32> {
    let (ra, rb) = (widened_ref(t, a), widened_ref(t, b));
    let same = |t: &mut Typer<'_>, x, y| t.u.is_subtype(x, y) && t.u.is_subtype(y, x);
    if !is_stable_ref(t, ra) || !same(t, ra, rb) {
        return None;
    }
    let ref_b = t.ref_type(b.prefix, b.sym);
    Some(if same(t, ra, ref_b) { -1 } else { 1 })
}

/// The reference to `c`, or the result type of a method without parameters (dotty's `widenExpr`).
fn widened_ref(t: &mut Typer<'_>, c: Candidate) -> TypeId {
    let tpe = t.ref_type(c.prefix, c.sym);
    match t.method_info(tpe) {
        Some(info) => t.u.by_name(info).unwrap_or(tpe),
        None => tpe,
    }
}

/// Tells whether `tpe` is a stable reference or another singleton type.
fn is_stable_ref(t: &mut Typer<'_>, tpe: TypeId) -> bool {
    match t.u.referenced(tpe) {
        Some(s) => t.u.symbol(s).is_stable_val(),
        None => t.u.is_singleton(tpe),
    }
}

/// Compares owners `x` and `y`: 1 if `x` derives from `y`, -1 the other way round, an object
/// counting as its companion class when the larger of the two objects inherits no implicits;
/// else 0 (dotty's `compareOwner`).
pub fn compare_owner(t: &mut Typer<'_>, x: Option<SymbolId>, y: Option<SymbolId>) -> i32 {
    let (Some(x), Some(y)) = (x, y) else { return 0 };
    if x == y {
        return 0;
    }
    if t.u.is_class(x) && t.u.is_class(y) {
        if t.u.derives_from(x, y) {
            return 1;
        }
        if t.u.derives_from(y, x) {
            return -1;
        }
    }
    match (t.u.is_module_class(x), t.u.is_module_class(y)) {
        (true, true) => {
            let (cx, cy) = (t.u.companion_class(x), t.u.companion_class(y));
            let r = compare_owner(t, cx, cy);
            let larger = if r < 0 { x } else { y };
            let own = implicit_members(t, larger, true).iter().all(|&m| t.u.symbol(m).owner == Some(larger));
            if own { r } else { 0 }
        }
        (true, false) => {
            let cx = t.u.companion_class(x);
            compare_owner(t, cx, Some(y))
        }
        (false, true) => {
            let cy = t.u.companion_class(y);
            compare_owner(t, Some(x), cy)
        }
        _ => 0,
    }
}

/// For two references to one member: 1 if `a`'s prefix is the more specific, -1 if `b`'s, an
/// object's prefix counting as its parents (dotty's `comparePrefixes`).
fn compare_prefixes(ty: &mut TypeOps<'_>, a: Candidate, b: Candidate) -> i32 {
    let (pa, pb) = (widened_prefix(ty.u, a.prefix), widened_prefix(ty.u, b.prefix));
    let wins_a = ty.unconstrained(|ty| relaxed_conforms(ty, pa, pb));
    let wins_b = ty.unconstrained(|ty| relaxed_conforms(ty, pb, pa));
    i32::from(wins_a) - i32::from(wins_b)
}

fn widened_prefix(u: &mut Universe, prefix: Option<TypeId>) -> TypeId {
    let Some(p) = prefix else { return u.intern_type(Type::NoPrefix) };
    let w = u.widen(p);
    match u.class_symbol(w) {
        Some(c) if u.is_module_class(c) && !u.symbol(c).is_package() => parents_of(u, w, c),
        _ => w,
    }
}
