// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/PatternTypeConstrainer.scala
//! The bounds the selector gives the types a typed pattern binds (dotty's
//! `constrainPatternType` on pattern-bound symbols).

use super::super::dependent_results::has_wildcard;
use super::super::type_ops::TypeOps;
use super::super::{Pt, Typer};
use super::Narrowing;
use super::constrain::constrain_pattern;
use super::pattern_type::constrain_pattern_type;
use crate::tpd::TNodeId;
use tasty::{SymbolId, Type, TypeId, TypeVars};

impl Narrowing {
    /// Types pattern type tree `tpt` against `pt`, the types it binds bounded by what the
    /// pattern conforming to the selector requires of them, those then known.
    pub fn bounded_pattern_type(&self, t: &mut Typer, tpt: TNodeId, pattern: bool, pt: Pt) -> TypeId {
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
            t.known_pattern_types.extend(syms);
            return tpe;
        }
        if !pattern || syms.is_empty() || t.is_top(sel) || has_top_alternative(t, sel) {
            return tpe;
        }
        if related_alternatives(t, tpe, sel) > 1 {
            t.unsupported_at(t.tpd.span(tpt), "type pattern against a union of related classes");
            return tpe;
        }
        let sel = match refines_invariantly(t, tpe, sel) {
            true => sel,
            false => match without_variant_args(t, sel) {
                Some(widened) => widened,
                None => {
                    if t.bound_by_variant_args(tpe, sel, &syms) {
                        t.known_pattern_types.extend(syms);
                    } else if t.gadt.cases > 0 && !nested_wildcards(t, sel) {
                        self.by_bound_types(t, (tpe, sel), &syms);
                    }
                    return tpe;
                }
            },
        };
        let mark = t.constraint.mark();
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
            let bounds = t.u.bounds(info).map(|(lo, hi)| (subst(t.u, lo), subst(t.u, hi)));
            let (lo, hi) = bounds.unwrap_or((tasty::NOTHING, tasty::ANY));
            t.constraint.declare(t.u, v, lo, hi);
            ok &= t.conforms(lo, v) && t.conforms(v, hi);
            declared.push((lo, hi));
        }
        let pat = subst(t.u, tpe);
        let ok = ok && constrain_pattern(t, pat, sel).unwrap_or(false);
        let bounds: Vec<(TypeId, TypeId)> = match ok {
            true => vars.iter().zip(declared).map(|(&v, d)| t.types().var_bounds_of(v, d)).collect(),
            false => Vec::new(),
        };
        t.constraint.rollback(mark);
        if !ok {
            match t.gadt.cases {
                0 => {
                    let span = t.tpd.span(tpt);
                    t.unsupported_at(span, "type pattern binding types narrowed outside a case");
                }
                _ => self.by_bound_types(t, (tpe, sel), &syms),
            }
            return tpe;
        }
        if bounds.iter().any(|&(lo, hi)| t.types().has_type_var(lo) || t.types().has_type_var(hi)) {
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
            t.known_pattern_types.insert(s);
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
        t.known_pattern_types.extend(registered);
    }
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

/// Tells whether pattern type `pat` against `sel` constrains every type argument of their
/// common base class: `pat`'s class final or a case class, or that base class's parameters
/// invariant (dotty's `assumeInvariantRefinement`, the variant arguments otherwise left
/// unconstrained); a wildcard argument of `sel` only where it bounds a pattern-bound type from
/// above; never for an opaque type seen from outside.
pub fn refines_invariantly(t: &mut Typer, pat: TypeId, sel: TypeId) -> bool {
    let sel = t.dealiased(sel);
    if let Type::Or(a, b, _) = *t.u.ty(sel) {
        return match (t.types().is_null_type(a), t.types().is_null_type(b)) {
            (true, _) => refines_invariantly(t, pat, b),
            (_, true) => refines_invariantly(t, pat, a),
            _ => refines_invariantly(t, pat, a) && refines_invariantly(t, pat, b),
        };
    }
    let widened = t.u.widen(sel);
    if t.is_opaque_ref(pat) || t.is_opaque_ref(widened) {
        return false;
    }
    if has_wildcard(t.u, widened) && !t.wildcards_bound_pattern_types(pat, widened) {
        return false;
    }
    let (Some(p), Some(s)) = (t.u.class_symbol(pat), t.u.class_symbol(widened)) else { return false };
    let flags = t.u.symbol(p).flags;
    if flags.has(tasty::tags::FINAL) || flags.has(tasty::tags::CASE) {
        return true;
    }
    let base = if t.u.derives_from(p, s) { s } else { p };
    t.u.variances(base).iter().all(|&v| v == 0)
}

/// Replaces the arguments at variant parameters of class or opaque type application `sel` by
/// `?` and drops its `Null` parts, as `Map[K, V]` becomes `Map[K, ?]`, since
/// `constrainSimplePatternType` leaves those arguments unconstrained; `None` if `sel` has a
/// wildcard argument or no invariant parameter.
pub fn without_variant_args(t: &mut Typer, sel: TypeId) -> Option<TypeId> {
    let sel = t.strip_null(sel);
    let sel = t.dealiased(sel);
    let sel = t.u.widen(sel);
    if has_wildcard(t.u, sel) {
        return None;
    }
    let (tycon, args) = t.u.applied(sel).map(|(tycon, args)| (tycon, args.to_vec()))?;
    let class = match t.is_opaque_ref(tycon) {
        true => t.referenced(tycon)?,
        false => t.u.class_symbol(tycon)?,
    };
    let variances = t.u.variances(class);
    if variances.len() != args.len() || variances.iter().all(|&v| v != 0) {
        return None;
    }
    let any = t.u.intern_type(Type::Bounds(tasty::NOTHING, tasty::ANY));
    let args: Vec<_> = args.iter().zip(&variances).map(|(&a, &v)| if v == 0 { a } else { any }).collect();
    Some(t.u.intern_applied(tycon, &args))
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
        let mut kept = |sub, sup, d| sub != sup && !self.has_type_var(d) && self.u.is_subtype(sub, sup);
        let lo = if kept(lo, lo_d, lo_d) { lo_d } else { lo };
        let hi = if kept(hi_d, hi, hi_d) { hi_d } else { hi };
        (lo, hi)
    }
}
