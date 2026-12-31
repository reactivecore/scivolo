// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/PatternTypeConstrainer.scala
//! The bounds the selector gives the types a typed pattern binds (dotty's
//! `constrainPatternType` on pattern-bound symbols).

use super::super::dependent_results::has_wildcard;
use super::super::type_ops::TypeOps;
use super::super::{Pt, Typer};
use super::Narrowing;
use super::constrain::constrain_pattern;
use super::invariant_refinement::constrained_selector;
use super::pattern_type::constrain_pattern_type;
use crate::tpd::TNodeId;
use tasty::{SymbolId, Type, TypeId, TypeVars};

impl Narrowing {
    /// Types pattern type tree `tpt` against `pt`, the types it binds bounded by what the
    /// pattern conforming to the selector requires of them, those then known; in a case, they are
    /// registered in the GADT constraint with those bounds, for the cases nested in it to narrow
    /// (dotty's `newPatternBoundSymbol` with `addToGadt`).
    pub fn bounded_pattern_type(&self, t: &mut Typer, tpt: TNodeId, pattern: bool, pt: Pt) -> TypeId {
        let tpe = self.bounded_type(t, tpt, pattern, pt);
        if !pattern || t.gadt.cases == 0 {
            return tpe;
        }
        let mut bound = Vec::new();
        t.pattern_types(tpt, &mut bound, false);
        let syms: Vec<SymbolId> = bound.into_iter().map(|(s, _)| s).collect();
        if !syms.is_empty() {
            let level = t.gadt.register(t.u, self.ctx);
            t.gadt.register_bound(t.u, &syms, level);
            t.gadt.bind(&syms);
        }
        tpe
    }

    fn bounded_type(&self, t: &mut Typer, tpt: TNodeId, pattern: bool, pt: Pt) -> TypeId {
        let tpe = t.tpd.tpe(tpt);
        let Pt::Type(sel) = pt else { return tpe };
        let mut bound = Vec::new();
        t.pattern_types(tpt, &mut bound, false);
        let syms: Vec<SymbolId> = bound.into_iter().map(|(s, _)| s).collect();
        if pattern && syms.is_empty() {
            self.by_type_pattern(t, tpe, sel);
        }
        if pattern
            && !syms.is_empty()
            && (t.only_against_wildcards(tpe, sel, &syms) || t.has_unapplied_bases(sel))
        {
            t.pattern.known_types.extend(syms);
            return tpe;
        }
        if !pattern || syms.is_empty() || t.is_top(sel) || has_top_alternative(t, sel) {
            return tpe;
        }
        if related_alternatives(t, tpe, sel) > 1 {
            match t.gadt.cases {
                0 => t.unsupported_at(t.tpd.span(tpt), "type pattern against a union of related classes"),
                _ => self.by_bound_types(t, (tpe, sel), &syms),
            }
            return tpe;
        }
        let Some(sel) = constrained_selector(t, tpe, sel) else {
            if t.bound_by_variant_args(tpe, sel, &syms) {
                t.pattern.known_types.extend(syms);
            } else if t.gadt.cases > 0 && !nested_wildcards(t, sel) {
                self.by_bound_types(t, (tpe, sel), &syms);
            }
            return tpe;
        };
        let Some(bounds) = t.unconstrained(|t| required_bounds(t, (tpe, sel), &syms)) else {
            match t.gadt.cases {
                0 => {
                    let span = t.tpd.span(tpt);
                    t.unsupported_at(span, "type pattern binding types narrowed outside a case");
                }
                _ => self.by_bound_types(t, (tpe, sel), &syms),
            }
            return tpe;
        };
        if bounds.iter().any(|&(lo, hi)| t.u.has_var(lo) || t.u.has_var(hi)) {
            return tpe;
        }
        for (&s, (lo, hi)) in syms.iter().zip(bounds) {
            let (lo, hi) = (t.with_class_params(lo), t.with_class_params(hi));
            let info = match lo == hi {
                true => Type::Alias(lo),
                false => Type::Bounds(lo, hi),
            };
            let info = t.u.intern_type(info);
            t.u.set_info(s, info);
            t.pattern.known_types.insert(s);
        }
        tpe
    }

    /// Narrows the GADT constraint by pattern type `pat` binding types `syms` against `sel`,
    /// those registered in it first (dotty's `typedBind` with `newPatternBoundSymbol`, then
    /// `constrainPatternType` in `typedTyped`); the bound types it narrows count as known.
    fn by_bound_types(&self, t: &mut Typer, (pat, sel): (TypeId, TypeId), syms: &[SymbolId]) {
        let level = t.gadt.register(t.u, self.ctx);
        t.gadt.register_bound(t.u, syms, level);
        constrain_pattern_type(t, pat, sel);
        t.gadt.bind(syms);
        let registered: Vec<SymbolId> = syms.iter().copied().filter(|&s| t.u.gadt().contains(s)).collect();
        t.pattern.known_types.extend(registered);
    }
}

/// Finds the bounds that pattern type `pat` conforming to `sel` requires of `syms`, the types it
/// binds, made type variables within their declared bounds; `None` if it cannot conform.
fn required_bounds(
    t: &mut Typer,
    (pat, sel): (TypeId, TypeId),
    syms: &[SymbolId],
) -> Option<Vec<(TypeId, TypeId)>> {
    let vars: Vec<TypeId> = syms.iter().map(|_| t.constraint.fresh(t.u)).collect();
    let subst = |u: &mut tasty::Universe, t: TypeId| {
        u.map_type(t, &mut |u, x| {
            let Some((None, s)) = u.sym_ref(x) else { return None };
            syms.iter().position(|&b| b == s).map(|i| vars[i])
        })
    };
    let mut ok = true;
    let mut declared = Vec::new();
    for (&s, &v) in syms.iter().zip(&vars) {
        let info = t.u.info(s);
        let (lo, hi) = t.u.bounds(info).unwrap_or((tasty::NOTHING, tasty::ANY));
        let lo = if t.refers_to(lo, syms) { tasty::NOTHING } else { subst(t.u, lo) };
        let hi = if t.refers_to(hi, syms) { tasty::ANY } else { subst(t.u, hi) };
        t.constraint.declare(t.u, v, lo, hi);
        ok &= t.conforms(lo, v) && t.conforms(v, hi);
        declared.push((lo, hi));
    }

    let pat = subst(t.u, pat);
    let ok = ok && constrain_pattern(t, pat, sel).unwrap_or(false);
    ok.then(|| {
        let bounds = vars.iter().zip(declared).map(|(&v, d)| t.types().var_bounds_of(v, d)).collect();
        t.with_own_upper_bounds(bounds, syms)
    })
}

/// Tells whether a wildcard argument of selector type `sel` has a bound with a wildcard argument,
/// as in `Map[? <: List[? <: K], ?]`.
fn nested_wildcards(t: &mut Typer, sel: TypeId) -> bool {
    let widened = t.u.widen(sel);
    let sel = t.dealiased(widened);
    let Some(args) = t.u.applied(sel).map(|(_, args)| args.to_vec()) else { return false };
    args.iter().any(|&a| t.u.bounds(a).is_some_and(|(lo, hi)| has_wildcard(t.u, lo) || has_wildcard(t.u, hi)))
}

/// Tells whether union `sel` has an alternative against which a pattern's type constrains none of
/// its bound types (`is_top`), as `TV` in `TV | Box[T]`; dotty's `necessaryEither` then keeps no
/// constraint of the other alternatives.
fn has_top_alternative(t: &mut Typer, sel: TypeId) -> bool {
    let sel = t.dealiased(sel);
    match *t.u.ty(sel) {
        Type::Or(a, b, _) => {
            t.is_top(a) || t.is_top(b) || has_top_alternative(t, a) || has_top_alternative(t, b)
        }
        _ => false,
    }
}

/// The number of alternatives of union `sel` whose class is a base class or a subclass of the
/// class of pattern type `pat`; the value bound then has the type of each of them.
fn related_alternatives(t: &mut Typer, pat: TypeId, sel: TypeId) -> usize {
    let sel = t.dealiased(sel);
    if let Type::Or(a, b, _) = *t.u.ty(sel) {
        return related_alternatives(t, pat, a) + related_alternatives(t, pat, b);
    }
    let widened = t.u.widen(sel);
    let (Some(p), Some(s)) = (t.u.class_symbol(pat), t.u.class_symbol(widened)) else { return 0 };
    usize::from(t.u.derives_from(p, s) || t.u.derives_from(s, p))
}

impl TypeOps<'_> {
    /// Gives the bounds of type variable `v` zonked, both its instance if it has one, each the
    /// one of its `declared` bounds it is equivalent to, as dotty's `addOneBound` keeps a bound
    /// within the one added.
    fn var_bounds_of(&mut self, v: TypeId, declared: (TypeId, TypeId)) -> (TypeId, TypeId) {
        let Some(id) = self.u.var(v) else { return (v, v) };
        let (lo, hi) = match self.constraint.instance(id) {
            Some(t) => (t, t),
            None => self.constraint.bounds(id),
        };
        let (lo, hi) = (self.zonk(lo), self.zonk(hi));
        let (lo_d, hi_d) = (self.zonk(declared.0), self.zonk(declared.1));
        let mut kept = |sub, sup, d| sub != sup && !self.u.has_var(d) && self.u.is_subtype(sub, sup);
        let lo = if kept(lo, lo_d, lo_d) { lo_d } else { lo };
        let hi = if kept(hi_d, hi, hi_d) { hi_d } else { hi };
        (lo, hi)
    }
}
