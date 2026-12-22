// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The members of an intersection from those of its sides (dotty's `goAnd`, `Denotation.meet`
//! with `mergeSingleDenot`).

use super::Typer;
use crate::ctx::{Ctx, Mode};
use tasty::tags::{PRIVATE, PRIVATEqualified, PROTECTED, PROTECTEDqualified};
use tasty::{Kind, SymbolId, Type, TypeId};

impl Typer<'_> {
    /// The members of `site`, an intersection, from those of its sides `ma` and `mb` as selected
    /// in `ctx`, all terms or all types: of each pair of matching term members the one dotty
    /// keeps, the others overloaded; none for two different type members or a matching pair
    /// dotty overloads (`needs_joint_member`).
    pub fn and_members(
        &mut self,
        site: TypeId,
        (ma, mb): (Vec<SymbolId>, Vec<SymbolId>),
        ctx: Option<Ctx>,
    ) -> Vec<SymbolId> {
        if ma.is_empty() || mb.is_empty() {
            return if ma.is_empty() { mb } else { ma };
        }
        let mut out = ma;
        for m in mb {
            if out.contains(&m) {
                continue;
            }
            if self.u.is_type_symbol(m) {
                return match out[..] {
                    [o] => self.merged_type_member(site, (o, m), ctx).map_or_else(Vec::new, |s| vec![s]),
                    _ => Vec::new(),
                };
            }
            for &s in out.iter().chain([&m]) {
                self.complete(s);
            }
            match out.iter().position(|&o| {
                self.u.info_matches(site, o, m)
                    && self.same_member(site, o, m)
                    && self.same_erased_params(site, o, m)
            }) {
                Some(k) => match self.merged(site, (out[k], m), ctx) {
                    Some(s) => out[k] = s,
                    None => return Vec::new(),
                },
                None => out.push(m),
            }
        }
        out
    }

    /// `and_members` of `ma` and `mb`; where they give none, those of their non-private members,
    /// as of `A & B` with `private type W = String` in `A` and `type W = Boolean` in `B`, whose
    /// private member dotty's `mergeSingleDenot` hides outside `A` (`isHidden`); a private term
    /// accessible in `ctx` is kept, as dotty joins it with the other side's.
    pub fn met_members(
        &mut self,
        site: TypeId,
        (ma, mb): (Vec<SymbolId>, Vec<SymbolId>),
        ctx: Option<Ctx>,
    ) -> Vec<SymbolId> {
        let met = self.and_members(site, (ma.clone(), mb.clone()), ctx);
        if !met.is_empty() || ma.is_empty() || mb.is_empty() {
            return met;
        }
        let public = |t: &mut Self, side: &[SymbolId]| -> Vec<SymbolId> {
            let shown =
                |t: &mut Self, s| !t.u.is_type_symbol(s) && ctx.is_some_and(|ctx| t.is_accessible(s, ctx));
            side.iter().copied().filter(|&s| !t.u.symbol(s).flags.has(PRIVATE) || shown(t, s)).collect()
        };
        let (pa, pb) = (public(self, &ma), public(self, &mb));
        if pa.len() == ma.len() && pb.len() == mb.len() {
            return met;
        }
        self.and_members(site, (pa, pb), ctx)
    }

    /// Of matching members `a` and `b` of `site`, the one whose denotation dotty keeps: the one
    /// accessible in `ctx` if the other is not, else by `symScore` the one whose type conforms to
    /// the other's, else the one recorded as the joint member of both; `None` where dotty
    /// overloads both or joins members not both public.
    fn merged(&mut self, site: TypeId, (a, b): (SymbolId, SymbolId), ctx: Option<Ctx>) -> Option<SymbolId> {
        if let Some(ctx) = ctx {
            let (hidden_a, hidden_b) = (!self.is_accessible(a, ctx), !self.is_accessible(b, ctx));
            if hidden_a != hidden_b {
                return Some(if hidden_a { b } else { a });
            }
        }
        let score = self.sym_score(site, a, b);
        let (ia, ib) = (self.u.side_member_info(site, a), self.u.side_member_info(site, b));
        let (ra, rb) = self.u.aligned_results((a, ia), (b, ib));
        if score <= 0 && self.u.is_subtype(rb, ra) {
            return Some(b);
        }
        if score >= 0 && self.u.is_subtype(ra, rb) {
            return Some(a);
        }
        if self.visibility(a) < 2 || self.visibility(b) < 2 {
            return None;
        }
        self.u.info_meet(ia, ib)?;
        let s = if score >= 0 { a } else { b };
        self.u.set_joint_member(site, s, (a, b));
        Some(s)
    }

    /// Whether members `a` and `b` of `site` erase to the same parameter types, as their
    /// signatures match.
    fn same_erased_params(&mut self, site: TypeId, a: SymbolId, b: SymbolId) -> bool {
        let (ia, ib) = (self.u.own_member_info(site, a), self.u.own_member_info(site, b));
        self.u.erased_method_type(ia).0 == self.u.erased_method_type(ib).0
    }

    /// Whether a reference to term member `name` of `prefix` in `ctx` needs a joint member
    /// (`needs_joint_member`), unless `ctx` looks up extension methods and none of the members of
    /// `prefix`, the self type for a class's `this`, is one.
    pub fn needs_joint_ref(&mut self, prefix: TypeId, name: &str, ctx: Ctx) -> bool {
        if !self.needs_joint_member(prefix, name, false) {
            return false;
        }
        if !ctx.mode.is(Mode::EXTENSION_METHOD) {
            return true;
        }
        let site = match *self.u.ty(prefix) {
            Type::This(c) => self.u.class_symbol(c).map_or(prefix, |k| self.u.self_type(k)),
            _ => prefix,
        };
        let members = self.type_members(site, name);
        members.into_iter().any(|s| self.u.symbol(s).is_extension())
    }

    /// Whether both sides of intersection `t`, or of one nested in it, have members `name`, types
    /// if `is_type`, else terms, that differ, which `and_members` cannot merge into one; `t` a
    /// `this` stands for its given self type, without the members private to other classes.
    pub fn needs_joint_member(&mut self, t: TypeId, name: &str, is_type: bool) -> bool {
        match *self.u.ty(t) {
            Type::This(c) => {
                let Some(k) = self.u.class_symbol(c) else { return false };
                self.ensure_self(k);
                if self.u.given_self_type(k).is_none() {
                    return false;
                }
                let self_type = self.u.self_type(k);
                self.joint_needed(self_type, name, is_type, Some(k))
            }
            _ => {
                let w = self.u.widen(t);
                let t = self.u.dealias(w);
                self.joint_needed(t, name, is_type, None)
            }
        }
    }

    /// `needs_joint_member` of `t`, without the members private to classes other than `self_of`
    /// when `t` is its self type.
    fn joint_needed(&mut self, t: TypeId, name: &str, is_type: bool, self_of: Option<SymbolId>) -> bool {
        let Type::And(a, b) = *self.u.ty(t) else { return false };
        let (mut ma, mut mb) = (self.side_members(a, name, self_of), self.side_members(b, name, self_of));
        for side in [&mut ma, &mut mb] {
            side.retain(|&s| self.u.is_type_symbol(s) == is_type);
        }
        let same = ma == mb && ma.iter().all(|&s| self.u.member_info(a, s) == self.u.member_info(b, s));
        let one_type = |t: &Self, ms: &[SymbolId]| matches!(ms, [m] if t.u.symbol(*m).kind == Kind::Type);
        let merged = one_type(self, &ma) && one_type(self, &mb);
        let nested = |t: &mut Self, side: TypeId| match self_of {
            Some(_) => {
                let w = t.u.widen(side);
                let side = t.u.dealias(w);
                t.joint_needed(side, name, is_type, self_of)
            }
            None => t.needs_joint_member(side, name, is_type),
        };
        !ma.is_empty() && !mb.is_empty() && !same && !merged
            || ma.is_empty() && nested(self, a)
            || mb.is_empty() && nested(self, b)
    }

    /// Positive to pick `a`, negative to pick `b` (dotty's `symScore`): the concrete one, the one
    /// whose owner comes first in `site`'s base classes, the one more visible, the method.
    pub fn sym_score(&mut self, site: TypeId, a: SymbolId, b: SymbolId) -> i32 {
        let (ca, cb) = (self.is_concrete(a), self.is_concrete(b));
        if ca != cb {
            return if ca { 1 } else { -1 };
        }
        let (oa, ob) = (self.u.symbol(a).owner, self.u.symbol(b).owner);
        if let (Some(oa), Some(ob)) = (oa, ob)
            && oa != ob
        {
            if self.u.derives_from(oa, ob) {
                return 1;
            }
            if self.u.derives_from(ob, oa) {
                return -1;
            }
            if let Some(first) = self.u.base_classes(site).into_iter().find(|&c| c == oa || c == ob) {
                return if first == oa { 1 } else { -1 };
            }
        }
        let (va, vb) = (self.visibility(a), self.visibility(b));
        if va != vb {
            return if va > vb { 1 } else { -1 };
        }
        match (self.u.symbol(a).kind == Kind::Def, self.u.symbol(b).kind == Kind::Def) {
            (true, false) => 1,
            (false, true) => -1,
            _ => 0,
        }
    }

    /// How far `s` is visible, as its access boundary is wide: private, protected or qualified,
    /// public.
    fn visibility(&self, s: SymbolId) -> u8 {
        let flags = self.u.symbol(s).flags;
        if flags.has(PRIVATE) {
            return 0;
        }
        let qualified = flags.has(PRIVATEqualified) || self.syms.private_within.contains_key(&s);
        u8::from(!(qualified || flags.has(PROTECTED) || flags.has(PROTECTEDqualified))) + 1
    }
}
