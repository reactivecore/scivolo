// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Base types of a type as instances of its base classes (dotty's `baseType`).

use super::context_memo::remembered;
use super::{Kind, SymbolId, Universe};
use crate::tags::OPAQUE;
use crate::types::{Type, TypeId};

/// How many aliases `base_type` follows between two classes.
pub const MAX_DEPTH: u32 = 64;
/// With fewer steps left than this, `base_type` gets all of them back at a parent.
const LOW_DEPTH: u32 = MAX_DEPTH / 2;

impl Universe {
    /// `t` seen as an instance of class `base`: `base` applied to the arguments `t` passes it
    /// through its parents; `None` if `t` does not derive from `base`. Remembered while the
    /// universe and the context of comparisons stay the same (dotty's `baseTypeCache`).
    pub fn base_type(&mut self, t: TypeId, base: SymbolId) -> Option<TypeId> {
        self.remembered_base_type(t, base, MAX_DEPTH)
    }

    fn remembered_base_type(&mut self, t: TypeId, base: SymbolId, depth: u32) -> Option<TypeId> {
        let compute = |u: &mut Self| u.base_type_within(t, base, depth);
        remembered(self, |u| &mut u.base_types, (t, base), compute)
    }

    fn base_type_within(&mut self, t: TypeId, base: SymbolId, depth: u32) -> Option<TypeId> {
        let Some(depth) = depth.checked_sub(1) else {
            self.budgets.base_type_cuts += 1;
            return None;
        };
        let ty = *self.ty(t);
        let (tycon, args) = match ty {
            Type::Applied(tycon, args) => (tycon, self.types_of(args).to_vec()),
            Type::And(a, b) => {
                return match (self.base_type_within(a, base, depth), self.base_type_within(b, base, depth)) {
                    (Some(x), Some(y)) => self.merged_bases(t, base, (x, y), true),
                    (x, y) => x.or(y),
                };
            }
            Type::Or(a, b, _) if let Some(kept) = self.without_bottom(a, b) => {
                return self.base_type_within(kept, base, depth);
            }
            Type::Or(a, b, _) => {
                let x = self.base_type_within(a, base, depth)?;
                let y = self.base_type_within(b, base, depth)?;
                return self.merged_bases(t, base, (x, y), false);
            }
            Type::This(u)
                if let Some(c) = self.class_symbol(u)
                    && !self.derives_from(c, base)
                    && let Some(given) = self.given_self_type(c) =>
            {
                return self.base_type_within(given, base, depth);
            }
            Type::This(u)
            | Type::Super(_, u)
            | Type::Annotated(u, _)
            | Type::Flexible(u)
            | Type::Refined(u, _, _)
            | Type::Rec(_, u)
            | Type::Alias(u)
            | Type::Bounds(_, u)
            | Type::Skolem(_, u) => {
                return self.base_type_within(u, base, depth);
            }
            Type::Match { bound, .. } => {
                let sup = self.try_normalize(t).unwrap_or(bound);
                return self.base_type_within(sup, base, depth);
            }
            Type::Constant(..) | Type::Str(_) => {
                let underlying = self.widen_once(t)?;
                return self.base_type_within(underlying, base, depth);
            }
            Type::TermRef(..) if self.resolve_ref(t).is_none() => {
                let underlying = self.widen(t);
                return (underlying != t).then(|| self.base_type_within(underlying, base, depth)).flatten();
            }
            _ => (t, Vec::new()),
        };
        let constructor = *self.ty(tycon);
        let (prefix, s) = match constructor {
            Type::Sym(p, s) => (p, s),
            Type::TypeRef(..) if self.resolve_ref(tycon).is_none() => {
                let upper = self.upper_step(t)?;
                return self.base_type_within(upper, base, depth);
            }
            Type::TypeRef(p, _) | Type::TermRef(p, _) => (Some(p), self.resolve_ref(tycon)?),
            Type::Applied(..) | Type::Lambda { .. } if !args.is_empty() => {
                let lambda = self.dealias(tycon);
                let applied = self.intern_applied(lambda, &args);
                let reduced = self.beta_reduced(applied);
                return (reduced != applied).then(|| self.base_type_within(reduced, base, depth)).flatten();
            }
            _ => return None,
        };
        if self.symbol(s).kind == Kind::Type && self.symbol(s).flags.has(OPAQUE) {
            if let Some(hi) = self.opaque_upper(t) {
                return self.base_type_within(hi, base, depth);
            }
            let underlying = self.opaque_underlying(s, prefix)?;
            let applied = match (args.is_empty(), self.ty(underlying)) {
                (true, _) => underlying,
                (false, Type::Lambda { .. }) => {
                    let applied = self.intern_applied(underlying, &args);
                    self.beta_reduced(applied)
                }
                _ => return None,
            };
            return self.base_type_within(applied, base, depth);
        }
        if self.symbol(s).kind != Kind::Class {
            let term = self.symbol(s).kind.is_term();
            if !term && !args.is_empty() {
                let dealiased = self.dealias(t);
                if dealiased != t {
                    return self.base_type_within(dealiased, base, depth);
                }
            }
            let dealiased = match (args.is_empty(), prefix) {
                (true, Some(p)) if term => self.member_info(p, s),
                (true, Some(p)) => {
                    let path = self.is_value_path(p) || self.is_self_type_member(p, s);
                    let refined = if path { self.refinement_info(p, s) } else { None };
                    let refined = refined.or_else(|| self.class_param_info(p, s));
                    let refined = refined.or_else(|| self.overriding_alias(p, s));
                    if let Some(refined) = refined.or_else(|| self.overriding_bounds(p, s)) {
                        return self.base_type_within(refined, base, depth);
                    }
                    let info = self.info(s);
                    let this = matches!(*self.ty(p), Type::This(_)) && self.symbol(s).kind == Kind::Type;
                    match self.symbol(s).owner {
                        Some(o) if (path || this) && self.symbol(o).kind == Kind::Class => {
                            self.as_seen_from(info, p, o)
                        }
                        Some(o)
                            if self.symbol(o).kind == Kind::Class && self.symbol(s).kind == Kind::Type =>
                        {
                            self.member_info(p, s)
                        }
                        _ => info,
                    }
                }
                (true, _) => self.info(s),
                (false, _) => self.expand_upper(tycon, &args)?,
            };
            let dealiased = self.by_name(dealiased).filter(|_| term).unwrap_or(dealiased);
            let dealiased = match *self.ty(dealiased) {
                Type::Rec(b, p) if term => {
                    self.map_type(p, &mut |u, x| (*u.ty(x) == Type::RecThis(b)).then_some(t))
                }
                _ => dealiased,
            };
            return self.base_type_within(dealiased, base, depth);
        }
        if s == base {
            return Some(t);
        }
        if !self.derives_from(s, base) || self.is_null_without(s, base) {
            return None;
        }
        if !args.is_empty() {
            let unapplied = self.remembered_base_type(tycon, base, depth)?;
            return Some(self.subst_approx(unapplied, s, &args));
        }
        let join = !self.type_params(base).is_empty();
        let mut joined = None;
        let mut parents = self.parents(s);
        if !join {
            parents.reverse();
        }
        for parent in parents {
            let Some(class) = self.class_symbol(parent).filter(|&p| self.derives_from(p, base)) else {
                continue;
            };
            let nearer = depth < LOW_DEPTH && self.linearization(class).len() < self.linearization(s).len();
            let depth = if nearer { MAX_DEPTH } else { depth };
            let parent = match (prefix, self.symbol(s).owner) {
                (Some(p), Some(o)) if self.symbol(o).kind == Kind::Class => self.as_seen_from(parent, p, o),
                _ => parent,
            };
            let Some(found) = self.remembered_base_type(parent, base, depth) else { continue };
            if !join {
                return Some(found);
            }
            joined = Some(match joined {
                Some(j) => self.merged_bases(t, base, (j, found), true)?,
                None => found,
            });
        }
        joined
    }

    /// Finds the part of union `a | b` other than a bottom part below it: `Nothing`, or `Null`
    /// without safe nulls (dotty's `isBottomType`).
    fn without_bottom(&mut self, a: TypeId, b: TypeId) -> Option<TypeId> {
        let (d, safe) = (self.defn(), self.modes.null_mode.safe);
        let bottom =
            |u: &Self, t| matches!(*u.ty(t), Type::Sym(_, s) if s == d.nothing || s == d.null && !safe);
        [(a, b), (b, a)].into_iter().find(|&(x, y)| bottom(self, x) && self.is_subtype(x, y)).map(|(_, y)| y)
    }

    /// Whether `c` is `Null` under explicit nulls, whose parents are `Any` and `Matchable`, and
    /// `base` is neither.
    fn is_null_without(&self, c: SymbolId, base: SymbolId) -> bool {
        let b = self.defn();
        self.modes.null_mode.explicit && c == b.null && base != b.any && base != b.matchable
    }

    /// Whether `prefix` is the `this` of a class with a given self type and type member `s` is a
    /// member of that self type the class does not inherit.
    fn is_self_type_member(&mut self, prefix: TypeId, s: SymbolId) -> bool {
        let Some(c) = self.this_of(prefix).and_then(|t| self.class_symbol(t)) else { return false };
        let owner = self.symbol(s).owner;
        self.symbol(s).kind == Kind::Type
            && self.given_self_type(c).is_some()
            && owner.is_some_and(|o| self.symbol(o).kind == Kind::Class && !self.derives_from(c, o))
    }
}
