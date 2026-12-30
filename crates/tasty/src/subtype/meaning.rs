//! What a type symbol or a refinement-only type member stands for through a prefix.

use super::refs::Meaning;
use crate::types::{NameId, Type, TypeId};
use crate::{ANY, Kind, NOTHING, SymbolId, Universe};

impl Universe {
    /// Determines whether private type member `s` is out of reach through `prefix`, where the name
    /// no longer resolves: `this` of a class other than its owner, or a path to an instance of a
    /// subclass of its owner (dotty's "private member in a base class").
    pub fn is_hidden_private(&mut self, s: SymbolId, prefix: TypeId) -> bool {
        let sym = self.symbol(s);
        if sym.kind != Kind::Type || !sym.is_private() {
            return false;
        }
        let Some(owner) = sym.owner else { return false };
        if let Some(this) = self.this_of(prefix) {
            return self.class_symbol(this).is_some_and(|c| c != owner);
        }
        if !self.is_value_path(prefix) {
            return false;
        }
        let widened = self.widen(prefix);
        self.class_symbol(widened).is_some_and(|c| c != owner && self.derives_from(c, owner))
    }

    /// Determines the info of class type parameter `p` selected on `prefix`, as `Ord[?]#T`: an
    /// alias of the argument `prefix`'s base type gives it, or a wildcard's bounds met with those
    /// of `p` as seen from `prefix` (dotty's `argDenot`); `None` for a `this` prefix.
    pub fn class_param_info(&mut self, prefix: TypeId, p: SymbolId) -> Option<TypeId> {
        Some(match class_param_arg(self, p, prefix)? {
            Meaning::Alias(a) => self.intern_type(Type::Alias(a)),
            Meaning::Abstract(lo, hi) => self.intern_type(Type::Bounds(lo, hi)),
            _ => return None,
        })
    }

    /// Determines the bounds of `t`, a type member selected on a union, where it is abstract, as
    /// `A & B` and `A | B` for the `R` of a value of `G { type R = A }` or of one of
    /// `G { type R = B }` (dotty's `goOr` of `findMember`); `None` for another type.
    pub fn union_member_bounds(&mut self, t: TypeId) -> Option<(TypeId, TypeId)> {
        let (Type::Sym(Some(prefix), _) | Type::TypeRef(prefix, _)) = *self.ty(t) else { return None };
        if !matches!(self.ty(prefix), Type::Or(..)) {
            return None;
        }
        let selected = match *self.ty(t) {
            Type::Sym(_, s) => meaning(self, s, Some(prefix)),
            Type::TypeRef(_, name) => refined_meaning(self, prefix, name)?,
            _ => return None,
        };
        match selected {
            Meaning::Abstract(lo, hi) => Some((lo, hi)),
            _ => None,
        }
    }

    /// Checks whether `t`, dealiased, refers to class `c` itself rather than to a type bounded
    /// by it, as `Any` but not `U <: Any` (dotty's `isExactlyAny`, `isExactlyNothing`).
    pub fn is_exactly(&mut self, t: TypeId, c: SymbolId) -> bool {
        let t = self.dealias(t);
        self.referenced(t) == Some(c)
    }
}

/// What type member `name` stands for by a refinement of `prefix`'s type.
pub fn refined_meaning(u: &mut Universe, prefix: TypeId, name: NameId) -> Option<Meaning> {
    if let Type::Or(p, q, _) = *u.ty(prefix)
        && joins_refinements(u, p, q)
        && let (Some(on_p), Some(on_q)) = (refined_meaning(u, p, name), refined_meaning(u, q, name))
        && let Some(joined) = joined(u, on_p, on_q)
    {
        return Some(joined);
    }
    let info = u.refinement_named(prefix, name)?;
    match *u.ty(info) {
        Type::Alias(a) => Some(Meaning::Alias(a)),
        Type::Bounds(lo, hi) => Some(Meaning::Abstract(lo, hi)),
        _ => None,
    }
}

/// Intersects bounds `x` and `y` without comparing (`safe_bounds_and`).
fn safe_meet(u: &mut Universe, (lo1, hi1): (TypeId, TypeId), (lo2, hi2): (TypeId, TypeId)) -> Meaning {
    let (x, y) = (u.intern_type(Type::Bounds(lo1, hi1)), u.intern_type(Type::Bounds(lo2, hi2)));
    let met = u.safe_bounds_and(x, y);
    let (lo, hi) = u.bounds(met).unwrap_or((NOTHING, ANY));
    Meaning::Abstract(lo, hi)
}

/// What class type parameter `p` stands for through value `prefix`: the argument its type's base
/// type gives it, a wildcard the alias it gives a variant `p` or else its bounds, intersected
/// with those of `p` as seen from `prefix` unless dotty would alias them, as `<: Ord[Ord[?]#T]`
/// for `T <: Ord[T]` of `Ord[?]` (dotty's `argDenot`); `None` for a `this` prefix.
fn class_param_arg(u: &mut Universe, p: SymbolId, prefix: TypeId) -> Option<Meaning> {
    let arg = u.arg_for_param(prefix, p)?;
    if let Some(alias) = u.wildcard_param_alias(prefix, p) {
        return Some(Meaning::Alias(alias));
    }
    let Some((lo, hi)) = u.bounds(arg) else { return Some(Meaning::Alias(arg)) };
    let info = u.info(p);
    let (Some((plo, phi)), Some(class)) = (u.bounds(info), u.symbol(p).owner) else {
        return Some(Meaning::Abstract(lo, hi));
    };
    let b = u.defn();
    let (nothing, any) = (b.nothing, b.any);
    let is = |u: &mut Universe, t, c| u.is_exactly(t, c);
    let variance = u.symbol(p).variance();
    if variance > 0 && is(u, plo, nothing) || variance < 0 && is(u, phi, any) {
        return Some(Meaning::Abstract(lo, hi));
    }
    let (plo, phi) = (u.as_seen_from(plo, prefix, class), u.as_seen_from(phi, prefix, class));
    let lo = match (is(u, lo, nothing), is(u, plo, nothing)) {
        (_, true) => lo,
        (true, false) => plo,
        _ => u.intern_type(Type::Or(lo, plo, false)),
    };
    let hi = match (is(u, hi, any), is(u, phi, any)) {
        (_, true) => hi,
        (true, false) => phi,
        _ => u.intern_type(Type::And(hi, phi)),
    };
    Some(Meaning::Abstract(lo, hi))
}

/// What symbol `s` stands for when referred to through `prefix`; for a type, remembered while the
/// universe and the context of comparisons stay the same (dotty's `NamedType.lastDenotation`).
pub fn meaning(u: &mut Universe, s: SymbolId, prefix: Option<TypeId>) -> Meaning {
    match u.symbol(s).kind {
        Kind::Class => Meaning::Class(s),
        Kind::Type | Kind::TypeParam => u.remembered_meaning(s, prefix, |u| type_meaning(u, s, prefix)),
        _ => Meaning::Term(s),
    }
}

/// Tells whether the join of `p` and `q` keeps the refinements both have: not if both are classes
/// with refinements, as `G { type R = Int } | G { type R = Int }`, which join to `G`, but if one is
/// a value (dotty's `approximateOr`, which widens a value and drops the part below the other
/// before it intersects the base classes).
fn joins_refinements(u: &mut Universe, p: TypeId, q: TypeId) -> bool {
    [p, q].into_iter().any(|t| {
        let mut t = u.dealias(t);
        while let Type::Refined(parent, ..) = *u.ty(t) {
            t = u.dealias(parent);
        }
        u.class_args(t).is_none() && !u.is_class_by_path(t)
    })
}

/// Determines what a type member of a union of values stands for that both give an alias, `on_p`
/// and `on_q`: the alias if it is the same, as `Int` for the `R` of two values of
/// `G { type R = Int }`, else a type between the intersection and the union of the two (dotty's
/// `goOr` of `findMember`, which searches the join, whose refinements `mergeRefinedOrApplied` joins).
fn joined(u: &mut Universe, on_p: Meaning, on_q: Meaning) -> Option<Meaning> {
    let (Meaning::Alias(on_p), Meaning::Alias(on_q)) = (on_p, on_q) else { return None };
    if u.dealias(on_p) == u.dealias(on_q) {
        return Some(Meaning::Alias(on_p));
    }
    Some(Meaning::Abstract(u.glb(on_p, on_q), u.lub(on_p, on_q)))
}

/// What type or type parameter `s` stands for when referred to through `prefix`.
fn type_meaning(u: &mut Universe, s: SymbolId, prefix: Option<TypeId>) -> Meaning {
    let seen = |u: &mut Universe, t: TypeId| match (prefix, u.symbol(s).owner) {
        (Some(p), Some(owner)) if u.symbol(owner).kind == Kind::Class => u.as_seen_from(t, p, owner),
        _ => t,
    };
    let name = u.interned_name(s);
    let member = u.symbol(s).kind == Kind::Type;
    if member && prefix.is_some_and(|p| u.is_hidden_private(s, p)) {
        return Meaning::Unknown;
    }
    if let Some(Type::Or(p, q, _)) = prefix.filter(|_| member).map(|p| *u.ty(p))
        && joins_refinements(u, p, q)
    {
        let (on_p, on_q) = (meaning(u, s, Some(p)), meaning(u, s, Some(q)));
        let refined = [p, q].into_iter().all(|t| u.refinement_named(t, name).is_some());
        match joined(u, on_p, on_q) {
            Some(joined) if refined || matches!(joined, Meaning::Alias(_)) => return joined,
            _ => {}
        }
    }
    let met = prefix.filter(|_| member).and_then(|p| u.met_refinement(p, s));
    match met.map(|m| *u.ty(m)) {
        Some(Type::Alias(a)) => return Meaning::Alias(a),
        Some(Type::Bounds(lo, hi)) => return Meaning::Abstract(lo, hi),
        _ => {}
    }
    if let Some(refined) = prefix.filter(|_| member).and_then(|p| refined_meaning(u, p, name)) {
        let info = u.info(s);
        return match (refined, *u.ty(info), prefix) {
            (Meaning::Abstract(lo, hi), Type::Bounds(lo2, hi2), Some(p)) => {
                let (lo2, hi2) = (seen(u, lo2), seen(u, hi2));
                let meet = |u: &mut Universe| Meaning::Abstract(u.lub(lo2, lo), u.glb(hi2, hi));
                u.meet_unless_cyclic(p, s, meet, |u| safe_meet(u, (lo2, hi2), (lo, hi)))
            }
            (refined, ..) => refined,
        };
    }
    if let Some(arg) = prefix.filter(|_| !member).and_then(|p| class_param_arg(u, s, p)) {
        return arg;
    }

    let opaque = u.visible_opaque_alias(s, prefix);
    if let Some(alias) = opaque.or_else(|| u.alias_of(s)) {
        let seen = seen(u, alias);
        let Some(p) = prefix.filter(|_| member) else { return Meaning::Alias(seen) };
        let info = u.intern_type(Type::Alias(seen));
        let owner = u.symbol(s).owner.filter(|&o| u.symbol(o).kind == Kind::Class);
        let ranged = owner.and_then(|o| u.alias_ranged_on_this(alias, p, o));
        let approximated = ranged.unwrap_or_else(|| u.alias_info_seen_from_unstable(info, p));
        return match *u.ty(approximated) {
            _ if approximated == info => Meaning::Alias(seen),
            Type::Lambda { binder, params, result } => {
                let (lo, hi) = u.bounds(result).unwrap_or((NOTHING, ANY));
                let lo = u.intern_type(Type::Lambda { binder, params, result: lo });
                let hi = u.intern_type(Type::Lambda { binder, params, result: hi });
                Meaning::Abstract(lo, hi)
            }
            _ => {
                let (lo, hi) = u.bounds(approximated).unwrap_or((NOTHING, ANY));
                Meaning::Abstract(lo, hi)
            }
        };
    }
    if let Some(alias) = prefix.filter(|_| member).and_then(|p| u.overriding_alias(p, s)) {
        return Meaning::Alias(alias);
    }
    if let Some(info) = prefix.filter(|_| member).and_then(|p| u.overriding_bounds(p, s))
        && let Type::Bounds(lo, hi) = *u.ty(info)
    {
        return Meaning::Abstract(lo, hi);
    }
    if let Some((lo, hi)) = u.opaque_bounds(s) {
        return Meaning::Abstract(seen(u, lo), seen(u, hi));
    }

    let info = u.info(s);
    match *u.ty(info) {
        Type::Bounds(lo, hi) => Meaning::Abstract(seen(u, lo), seen(u, hi)),
        Type::Lambda { binder, params, result } => {
            let variances = u.variances(s);
            u.declare_lambda_variances(binder, variances);
            let (lo, hi) = u.bounds(result).unwrap_or((NOTHING, ANY));
            let lambda = |u: &mut Universe, body| {
                let body = seen(u, body);
                u.intern_type(Type::Lambda { binder, params, result: body })
            };
            Meaning::Abstract(lambda(u, lo), lambda(u, hi))
        }
        _ => Meaning::Abstract(NOTHING, ANY),
    }
}
