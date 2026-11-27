// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The members of a type (dotty's `Type.member`, `findMember`).

use super::Typer;
use crate::ctx::Ctx;
use tasty::{Kind, SymbolId, Type, TypeId, TypeVars};

/// How many steps through bounds, aliases and parts finding a member may take.
const MAX_MEMBER_DEPTH: u32 = 32;

impl Typer<'_> {
    /// The members named `name` of type `t`.
    pub fn type_members(&mut self, t: TypeId, name: &str) -> Vec<SymbolId> {
        let found = self.members_within(t, name, (MAX_MEMBER_DEPTH, None));
        self.without_clashing(found)
    }

    /// The members named `name` of type `t` as selected in `ctx`: of an intersection's matching
    /// members, those inaccessible in `ctx` hidden.
    pub fn type_members_in(&mut self, t: TypeId, name: &str, ctx: Ctx) -> Vec<SymbolId> {
        let found = self.members_within(t, name, (MAX_MEMBER_DEPTH, Some(ctx)));
        self.without_clashing(found)
    }

    /// The members named `name` of type `t`, none if finding them takes more than `depth` steps
    /// through bounds, aliases and parts.
    fn members_within(&mut self, t: TypeId, name: &str, (depth, ctx): (u32, Option<Ctx>)) -> Vec<SymbolId> {
        let Some(depth) = depth.checked_sub(1) else { return Vec::new() };
        let within = (depth, ctx);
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
                        let found = self.members_within(self_type, name, within);
                        if found.is_empty() {
                            return self.own_type_param_over_self(k, name);
                        }
                        self.self_type_members(k, found, name)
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
                            .or_else(|| super::seen_from::class_param_arg(self.u, t))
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
            Type::Alias(a)
            | Type::Bounds(_, a)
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
                let (ma, mb) = (self.members_within(a, name, within), self.members_within(b, name, within));
                if ma.is_empty() && self.needs_joint_member(a, name)
                    || mb.is_empty() && self.needs_joint_member(b, name)
                {
                    return Vec::new();
                }
                self.and_members(t, (ma, mb), ctx)
            }
            Type::Or(a, b, _) => match self.u.join(t) {
                Some(j) if !matches!(self.u.ty(j), Type::Or(..)) => self.members_within(j, name, within),
                _ if self.u.dealias(a) == self.u.dealias(b) => self.members_within(a, name, within),
                _ => Vec::new(),
            },
            _ => match self.abstract_applied_upper(t) {
                Some(upper) => self.members_within(upper, name, within),
                None => self.u.class_symbol(t).map_or_else(Vec::new, |c| self.class_members(c, name)),
            },
        }
    }

    /// Of members `found` of the self type of class `k`, those not private to another class; if
    /// none, the non-private members of the self type (dotty's `goThis`).
    fn self_type_members(&mut self, k: SymbolId, mut found: Vec<SymbolId>, name: &str) -> Vec<SymbolId> {
        found.retain(|&s| {
            !self.u.symbol(s).flags.has(tasty::tags::PRIVATE) || self.u.symbol(s).owner == Some(k)
        });
        if !found.is_empty() {
            return found;
        }
        let self_type = self.u.self_type(k);
        self.non_private_members(self_type, name)
    }

    /// The upper bound of `t`, `F[args]` for an abstract type `F` bounded by a type lambda, applied
    /// to `args`; for `p.F`, the bounds of `F` and of the members overriding it in `p`'s class
    /// met, as `md.ThisTree[U]` of an `md: MemberDef[U]` is bounded by `MemberDef[U]`.
    fn abstract_applied_upper(&mut self, t: TypeId) -> Option<TypeId> {
        let (tycon, args) = self.u.applied(t).map(|(tycon, args)| (tycon, args.to_vec()))?;
        let s = self.u.referenced(tycon)?;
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

    /// `t`, a type variable without instance but with a lower bound, or a flexible one,
    /// instantiated from below, so that members can be selected on it (dotty's `isFullyDefined`
    /// with `ForceDegree.failBottom` in `typedSelect`).
    pub fn instantiated_selected(&mut self, t: TypeId) -> TypeId {
        let t = self.zonk(t);
        let var = match *self.u.ty(t) {
            Type::Flexible(inner) => inner,
            _ => t,
        };
        if let Some(v) = self.u.var(var)
            && self.constraint.bounds(v).0 != tasty::NOTHING
            && self.instantiate_var(v, true).is_ok()
        {
            return self.zonk(t);
        }
        t
    }
}
