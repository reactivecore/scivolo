// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The members of a type (dotty's `Type.member`, `findMember`).

use super::Typer;
use crate::ctx::Ctx;
use tasty::{Kind, SymbolId, Type, TypeId, TypeVars};

/// How many steps through references, bounds and parts finding a member may take.
const MAX_MEMBER_DEPTH: u32 = 64;

/// How a search for members goes on in a part of a type.
#[derive(Clone, Copy)]
struct Within {
    /// How many steps through references, bounds and parts it may still take.
    depth: u32,
    /// Where the members are selected, if the inaccessible ones of an intersection are hidden.
    ctx: Option<Ctx>,
    /// The outermost intersection, from which the members of nested ones are seen (the `pre` of
    /// dotty's `findMember`).
    site: Option<TypeId>,
    /// The class whose self type is searched, if any: the members private to other classes are
    /// left out of its intersections before they are met (dotty's `goThis`).
    self_of: Option<SymbolId>,
}

impl Typer<'_> {
    /// The members named `name` of type `t`.
    pub fn type_members(&mut self, t: TypeId, name: &str) -> Vec<SymbolId> {
        let within = Within { depth: MAX_MEMBER_DEPTH, ctx: None, site: None, self_of: None };
        let found = self.members_within(t, name, within);
        self.without_clashing(found)
    }

    /// The members named `name` of type `t` as selected in `ctx`: of an intersection's matching
    /// members, those inaccessible in `ctx` hidden.
    pub fn type_members_in(&mut self, t: TypeId, name: &str, ctx: Ctx) -> Vec<SymbolId> {
        let within = Within { depth: MAX_MEMBER_DEPTH, ctx: Some(ctx), site: None, self_of: None };
        let found = self.members_within(t, name, within);
        self.without_clashing(found)
    }

    /// The members named `name` of `t`, a part of the self type of class `self_of` if given, then
    /// as `self_type_members` sees them.
    pub fn side_members(&mut self, t: TypeId, name: &str, self_of: Option<SymbolId>) -> Vec<SymbolId> {
        let Some(k) = self_of else { return self.type_members(t, name) };
        let within = Within { depth: MAX_MEMBER_DEPTH, ctx: None, site: None, self_of };
        let found = self.members_within(t, name, within);
        let found = self.self_type_members(k, (found, t), name);
        self.without_clashing(found)
    }

    /// The members named `name` of type `t`, none if finding them takes more steps than `within`
    /// allows.
    fn members_within(&mut self, t: TypeId, name: &str, within: Within) -> Vec<SymbolId> {
        let Within { depth, site, .. } = within;
        let Some(depth) = depth.checked_sub(1) else { return Vec::new() };
        let within = Within { depth, ..within };
        if let Some(hi) = self.u.opaque_upper(t) {
            return self.members_within(hi, name, within);
        }
        let node = *self.u.ty(t);
        if let Type::Applied(tycon, _) = node {
            self.complete_overriders(tycon);
        }
        if let Some(p) = self.u.package_of(t) {
            return self.package_members(p, name);
        }
        match node {
            Type::This(c) => {
                let class = self.u.class_symbol(c);
                if let Some(k) = class {
                    self.ensure_self(k);
                }
                match class.filter(|&k| self.u.given_self_type(k).is_some()) {
                    Some(k) => {
                        let self_type = self.u.self_type(k);
                        let mut found =
                            self.members_within(self_type, name, Within { self_of: Some(k), ..within });
                        if !found.iter().any(|&s| self.u.is_type_symbol(s)) {
                            found.extend(self.own_type_param_over_self(k, name));
                        }
                        self.self_type_members(k, (found, self_type), name)
                    }
                    None => self.members_within(c, name, within),
                }
            }
            Type::Super(this, p) if matches!(self.u.ty(p), Type::And(..)) => {
                let Some(c) = self.u.this_of(this) else { return Vec::new() };
                self.u.class_symbol(c).map_or_else(Vec::new, |c| self.super_members(c, name))
            }
            Type::Super(_, p) | Type::Skolem(_, p) => self.members_within(p, name, within),
            Type::TermRef(p, _) if self.referenced(t).is_some() => {
                let sym = self.referenced(t).map(|s| self.u.intern_type(Type::Sym(Some(p), s)));
                self.members_within(sym.unwrap_or(t), name, within)
            }
            Type::Constant(..) | Type::Str(_) | Type::TermRef(..) => {
                let widened = self.u.widen(t);
                self.members_within(widened, name, within)
            }
            Type::Sym(prefix, s) => match self.u.symbol(s).kind {
                Kind::Package => self.package_members(s, name),
                Kind::Class => self.class_members(s, name),
                Kind::Val if self.u.symbol(s).flags.has(tasty::tags::OBJECT) => {
                    self.u.module_class(s).map_or_else(Vec::new, |c| self.class_members(c, name))
                }
                _ => {
                    self.complete(s);
                    self.complete_overriders(t);
                    let info = match prefix {
                        Some(p) if !self.u.is_type_symbol(s) => {
                            let info = self.u.member_info(p, s);
                            let info = self.resolve_class_params(info);
                            self.instantiated_selected(info)
                        }
                        _ => prefix
                            .and_then(|p| self.u.refinement_info(p, s))
                            .or_else(|| prefix.and_then(|p| self.u.class_param_info(p, s)))
                            .or_else(|| self.u.opaque_underlying(s, prefix))
                            .or_else(|| prefix.and_then(|p| self.u.overriding_alias(p, s)))
                            .or_else(|| prefix.and_then(|p| self.u.overriding_bounds(p, s)))
                            .unwrap_or_else(|| match prefix {
                                Some(p) => self.u.member_info(p, s),
                                None => self.u.info(s),
                            }),
                    };
                    let info = self.u.by_name(info).unwrap_or(info);
                    self.members_within(info, name, within)
                }
            },
            Type::Alias(a) => self.members_within(a, name, Within { depth: depth + 1, ..within }),
            Type::Bounds(_, a)
            | Type::Refined(a, ..)
            | Type::Rec(_, a)
            | Type::Flexible(a)
            | Type::Annotated(a, _) => self.members_within(a, name, within),
            Type::Applied(..) | Type::TypeRef(..) if self.u.dealias(t) != t => {
                let dealiased = self.u.dealias(t);
                self.members_within(dealiased, name, within)
            }
            Type::Match { bound, .. } => {
                let sup = self.u.try_normalize(t).unwrap_or(bound);
                self.members_within(sup, name, within)
            }
            Type::Var(v) => {
                let under = self.constraint.instance(v).unwrap_or(self.constraint.bounds(v).1);
                self.members_within(under, name, within)
            }
            Type::And(a, b) => {
                self.intersection_members((a, b), name, Within { site: Some(site.unwrap_or(t)), ..within })
            }
            Type::Or(a, b, _) => match self.u.join(t) {
                Some(j) if !matches!(self.u.ty(j), Type::Or(..)) => self.members_within(j, name, within),
                _ if self.u.dealias(a) == self.u.dealias(b) => self.members_within(a, name, within),
                _ => Vec::new(),
            },
            Type::TypeRef(p, n) => {
                let under = match self.u.resolve_ref(t) {
                    Some(s) => Some(self.u.intern_type(Type::Sym(Some(p), s))),
                    None => self.u.refinement_named(p, n),
                };
                under.map_or_else(Vec::new, |under| self.members_within(under, name, within))
            }
            _ => match self.abstract_applied_upper(t) {
                Some(upper) => self.members_within(upper, name, within),
                None => self.u.class_symbol(t).map_or_else(Vec::new, |c| self.class_members(c, name)),
            },
        }
    }

    /// The members named `name` of intersection `a & b`, seen from `within.site` (dotty's `goAnd`),
    /// in the self type of a class each side's as `self_type_members` sees them; the terms and the
    /// types each from `met_members`, none of a kind a side lacks where the other side needs a
    /// joint member.
    fn intersection_members(
        &mut self,
        (a, b): (TypeId, TypeId),
        name: &str,
        within: Within,
    ) -> Vec<SymbolId> {
        let Some(site) = within.site else { return Vec::new() };
        let mut sides = (self.members_within(a, name, within), self.members_within(b, name, within));
        if let Some(k) = within.self_of {
            sides.0 = self.self_type_members(k, (std::mem::take(&mut sides.0), a), name);
            sides.1 = self.self_type_members(k, (std::mem::take(&mut sides.1), b), name);
        }

        let mut out = Vec::new();
        for is_type in [false, true] {
            let of_kind = |u: &tasty::Universe, side: &[SymbolId]| -> Vec<SymbolId> {
                side.iter().copied().filter(|&s| u.is_type_symbol(s) == is_type).collect()
            };
            let (ma, mb) = (of_kind(self.u, &sides.0), of_kind(self.u, &sides.1));
            let refused = ma.is_empty() != mb.is_empty()
                && self.needs_joint_member(if ma.is_empty() { a } else { b }, name, is_type);
            if !refused {
                out.extend(self.met_members(site, (ma, mb), within.ctx));
            }
        }
        out
    }

    /// `and_members` of `ma` and `mb`; where they give none, those of their non-private members,
    /// as of `A & B` with `private type W = String` in `A` and `type W = Boolean` in `B`, whose
    /// private member dotty's `mergeSingleDenot` hides outside `A` (`isHidden`).
    fn met_members(
        &mut self,
        site: TypeId,
        (ma, mb): (Vec<SymbolId>, Vec<SymbolId>),
        ctx: Option<Ctx>,
    ) -> Vec<SymbolId> {
        let met = self.and_members(site, (ma.clone(), mb.clone()), ctx);
        if !met.is_empty() || ma.is_empty() || mb.is_empty() {
            return met;
        }
        let public = |u: &tasty::Universe, side: &[SymbolId]| -> Vec<SymbolId> {
            side.iter().copied().filter(|&s| !u.symbol(s).flags.has(tasty::tags::PRIVATE)).collect()
        };
        let (pa, pb) = (public(self.u, &ma), public(self.u, &mb));
        if pa.len() == ma.len() && pb.len() == mb.len() {
            return met;
        }
        self.and_members(site, (pa, pb), ctx)
    }

    /// Of members `found` of `part`, the self type of class `k` or a part of it, those not private
    /// to another class; if all its terms or all its types are, the non-private ones of `part` in
    /// their place (dotty's `goThis`).
    fn self_type_members(
        &mut self,
        k: SymbolId,
        (found, part): (Vec<SymbolId>, TypeId),
        name: &str,
    ) -> Vec<SymbolId> {
        let mut out = found.clone();
        out.retain(|&s| !self.private_to_other(s, k));
        for is_type in [false, true] {
            let of_kind = |u: &tasty::Universe, s: &SymbolId| u.is_type_symbol(*s) == is_type;
            if found.iter().any(|s| of_kind(self.u, s)) && !out.iter().any(|s| of_kind(self.u, s)) {
                let visible = self.non_private_members(part, name);
                out.extend(visible.into_iter().filter(|s| of_kind(self.u, s)));
            }
        }
        out
    }

    /// Whether member `s` is private to a class other than `k`, so not a member of `k`'s self type.
    pub fn private_to_other(&self, s: SymbolId, k: SymbolId) -> bool {
        self.u.symbol(s).flags.has(tasty::tags::PRIVATE) && self.u.symbol(s).owner != Some(k)
    }

    /// The upper bound of `t`, `F[args]` for an abstract type `F` bounded by a type lambda, applied
    /// to `args`; for `p.F`, the bounds of `F` and of the members overriding it in `p`'s class
    /// met, as `md.ThisTree[U]` of an `md: MemberDef[U]` is bounded by `MemberDef[U]`; for a `p.F`
    /// only a refinement declares, the bounds it gives.
    fn abstract_applied_upper(&mut self, t: TypeId) -> Option<TypeId> {
        let (tycon, args) = self.u.applied(t).map(|(tycon, args)| (tycon, args.to_vec()))?;
        let Some(s) = self.u.referenced(tycon) else { return self.u.expand_upper(tycon, &args) };
        if !matches!(self.u.symbol(s).kind, Kind::Type | Kind::TypeParam) {
            return None;
        }
        self.complete(s);
        self.complete_overriders(tycon);
        let info = match *self.u.ty(tycon) {
            Type::Sym(Some(p), _) => self.u.overriding_bounds(p, s),
            _ => None,
        };
        let info = info.unwrap_or_else(|| self.u.info(s));
        let (_, hi) = self.u.bounds(info)?;
        self.u.lambda(hi)?;
        let applied = self.u.intern_applied(hi, &args);
        Some(self.u.beta_reduced(applied))
    }
}
