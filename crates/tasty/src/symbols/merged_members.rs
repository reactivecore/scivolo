// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Denotations.scala
//! One member for the matching ones of an intersection's sides (dotty's `mergeSingleDenot`).

use super::{Kind, SymbolId, Universe};
use crate::tags::{PRIVATE, PRIVATEqualified, PROTECTED, PROTECTEDqualified};
use crate::types::{MAX_STEPS, NameId, Type, TypeId};

impl Universe {
    /// Determines the member a selection on `prefix` denotes of `found`, members of the same name
    /// and signature from the sides of an intersection, as `Denotation.meet` merges them (dotty's
    /// `mergeSingleDenot`): the one `symScore` allows whose type conforms to the other's, else the
    /// one `symScore` prefers, recorded as the joint member of both with the meet of their types;
    /// none where the types have no meet and dotty keeps both, overloaded.
    pub fn merged_member(&mut self, prefix: TypeId, found: &[SymbolId]) -> Option<SymbolId> {
        let (&first, rest) = found.split_first()?;
        rest.iter().try_fold(first, |a, &b| {
            let s = self.sym_score(prefix, a, b);
            let (ia, ib) = (self.side_member_info(prefix, a), self.side_member_info(prefix, b));
            let (ra, rb) = self.aligned_results((a, ia), (b, ib));
            if s <= 0 && self.is_subtype(rb, ra) {
                return Some(b);
            }
            if s >= 0 && self.is_subtype(ra, rb) {
                return Some(a);
            }
            self.info_meet(ia, ib)?;
            let joint = if s >= 0 { a } else { b };
            self.set_joint_member(prefix, joint, (a, b));
            Some(joint)
        })
    }

    /// Determines the value `name` of the intersection `t` widens to, both sides of which may have
    /// one, as `in` of `A & B` with `val in: A` in `A` and `val in: c.type` in `B`; of a value and a
    /// `def in: c.type`, the value, recorded as the joint member of both. `None` of another type.
    pub fn joint_value(&mut self, t: TypeId, name: NameId) -> Option<SymbolId> {
        let and = self.widened_intersection(t)?;
        let Type::And(a, b) = *self.ty(and) else { return None };
        let (x, y) = match (self.side_term(a, name), self.side_term(b, name)) {
            (Some(x), Some(y)) if x != y => (x, y),
            (x, y) => return x.or(y),
        };
        let value = match (self.symbol(x).kind, self.symbol(y).kind) {
            (Kind::Val, Kind::Val) => return self.merged_member(and, &[x, y]),
            (Kind::Val, _) => x,
            (_, Kind::Val) => y,
            _ => return None,
        };
        let (ix, iy) = (self.side_member_info(and, x), self.side_member_info(and, y));
        if self.info_meet(ix, iy).is_some() {
            self.set_joint_member(and, value, (x, y));
        }
        Some(value)
    }

    /// Determines the value `name` of `this` in class `c` with a given self type `S`, that of
    /// `S & C`, as `in` of `trait C extends A { self: B => }`; a private one only of `C` itself
    /// (dotty's `goThis` of `findMember`).
    pub fn self_value(&mut self, c: SymbolId, name: NameId) -> Option<SymbolId> {
        self.given_self_type(c)?;
        let this = self.self_type(c);
        self.joint_value(this, name)
            .filter(|&m| !self.symbol(m).flags.has(PRIVATE) || self.symbol(m).owner == Some(c))
    }

    /// Determines value or parameterless method `name` of side `t` of an intersection.
    fn side_term(&mut self, t: TypeId, name: NameId) -> Option<SymbolId> {
        self.joint_value(t, name).or_else(|| {
            let members = self.member_of_type(t, name);
            members.into_iter().find(|&m| match self.symbol(m).kind {
                Kind::Val => true,
                Kind::Def => {
                    let info = self.info(m);
                    !matches!(self.ty(info), Type::Method { .. } | Type::Poly { .. })
                }
                _ => false,
            })
        })
    }

    /// Finds the intersection `t` stands for through singleton types, aliases, refinements and
    /// upper bounds, as `A & B` of `x` with `x: X` and `X <: A & B`.
    fn widened_intersection(&mut self, mut t: TypeId) -> Option<TypeId> {
        for _ in 0..MAX_STEPS {
            let widened = self.widen(t);
            t = self.dealias(widened);
            t = match *self.ty(t) {
                Type::And(..) => return Some(t),
                Type::Refined(parent, ..) | Type::Rec(_, parent) => parent,
                _ => self.abstract_upper(t)?,
            };
        }
        None
    }

    /// Whether library member `s` has a body.
    pub fn is_concrete_library_member(&self, s: SymbolId) -> bool {
        self.body(s).is_some() || self.is_concrete_classfile_member(s)
    }

    /// Positive to pick `a`, negative to pick `b` (dotty's `symScore`): the concrete one, the one
    /// whose owner comes first in `prefix`'s base classes, the one more visible, the method.
    fn sym_score(&mut self, prefix: TypeId, a: SymbolId, b: SymbolId) -> i32 {
        let (ca, cb) = (self.is_concrete_library_member(a), self.is_concrete_library_member(b));
        if ca != cb {
            return if ca { 1 } else { -1 };
        }
        if let (Some(oa), Some(ob)) = (self.symbol(a).owner, self.symbol(b).owner)
            && oa != ob
        {
            if self.derives_from(oa, ob) {
                return 1;
            }
            if self.derives_from(ob, oa) {
                return -1;
            }
            if let Some(first) = self.base_classes(prefix).into_iter().find(|&c| c == oa || c == ob) {
                return if first == oa { 1 } else { -1 };
            }
        }
        let (va, vb) = (self.visibility(a), self.visibility(b));
        if va != vb {
            return if va > vb { 1 } else { -1 };
        }
        match (self.symbol(a).kind == Kind::Def, self.symbol(b).kind == Kind::Def) {
            (true, false) => 1,
            (false, true) => -1,
            _ => 0,
        }
    }

    /// How far library member `s` is visible, as its access boundary is wide: private, protected or
    /// qualified, public.
    fn visibility(&self, s: SymbolId) -> u8 {
        let flags = self.symbol(s).flags;
        if flags.has(PRIVATE) {
            return 0;
        }
        u8::from(![PRIVATEqualified, PROTECTED, PROTECTEDqualified].iter().any(|&f| flags.has(f))) + 1
    }
}
