// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//   compiler/src/dotty/tools/dotc/core/SymDenotations.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Unions of inferred types and of qualifiers members are selected on joined (dotty's
//! `widenUnion`).

use super::implicits::open_upper_bound;
use super::type_ops::TypeOps;
use super::{Refusal, Typer};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use tasty::{Type, TypeId, TypeVars};

impl Typer<'_> {
    /// `t` with top-level soft unions joined, hard ones simplified, type variables constrained to
    /// simplify them, under explicit nulls a top-level `| Null` kept (dotty's `widenUnion`); the
    /// unit's type members the parts name are completed first.
    pub fn widen_union(&mut self, t: TypeId) -> Result<TypeId, Refusal> {
        let w = self.types().widened(t);
        if !self.explicit_nulls || !matches!(self.u.ty(w), Type::Or(..)) {
            return self.widen_union_without_null(t);
        }
        let stripped = self.strip_null(w);
        if stripped == w {
            return self.widen_union_without_null(w);
        }
        let wide = self.widen_union_without_null(stripped)?;
        let d = self.u.dealias(wide);
        let Type::Or(_, _, soft) = *self.u.ty(w) else { unreachable!() };
        if self.u.sym_of(d) == Some(self.u.defn().any) {
            return Ok(wide);
        }
        let null = self.u.intern_type(Type::Sym(None, self.u.defn().null));
        Ok(self.u.intern_type(Type::Or(wide, null, soft)))
    }

    /// Determines the prefix of a member selected on `qual` of type `qual_tpe`. Where that is a
    /// union, it is widened as dotty's `findMember` of a class does: the type variables of its
    /// soft parts are constrained to join them, those their bounds then fix instantiated, and the
    /// type of `qual` settled again, as `Set[String]` for `(if c then xs.toSet else Set.empty)`
    /// in `(…) ++ more` (dotty's `simplify` after `adapt` to the selection). A path whose type is
    /// a union is kept.
    pub fn constrain_union_prefix(
        &mut self,
        qual: TNodeId,
        qual_tpe: TypeId,
        ctx: Ctx,
    ) -> Result<TypeId, Refusal> {
        if !matches!(self.u.ty(qual_tpe), Type::Or(..)) {
            return Ok(qual_tpe);
        }
        self.widen_union(qual_tpe)?;
        for v in self.open_vars(qual_tpe) {
            let (lo, hi) = self.constraint.bounds(v);
            if self.types().frozen_conforms(hi, lo) {
                self.instantiate_var(v, true)?;
            }
        }
        self.settle_type(qual, ctx);
        Ok(self.selected_qualifier_type(qual, false))
    }

    /// Constrains the type variables of each union that `t` selects a member on through a skolem
    /// so that its parts join, as `T1` and `T2` for `d(if c then of(1) else of(2))` with
    /// `def of[T](t: T): S { type St = T }` and `def d(s: S)(using N[s.St])` (dotty's
    /// `withPrefix`, which looks the member up by `ClassDenotation.findMember`).
    pub fn join_selected_unions(&mut self, t: TypeId) {
        let mut unions = Vec::new();
        self.u.for_each_part(t, &mut |u, part| {
            let pre = u.type_ref(part).map(|(pre, _)| pre).or_else(|| u.sym_ref(part)?.0);
            if let Some(Type::Skolem(_, on)) = pre.map(|pre| *u.ty(pre))
                && matches!(u.ty(on), Type::Or(..))
                && !unions.contains(&on)
            {
                unions.push(on);
            }
        });
        for union in unions.into_iter().filter(|&on| self.u.has_var(on)).collect::<Vec<_>>() {
            // The join itself is not used, only what it constrains.
            let _ = self.widen_union(union);
        }
    }

    fn widen_union_without_null(&mut self, t: TypeId) -> Result<TypeId, Refusal> {
        let t = self.types().widened(t);
        Ok(match *self.u.ty(t) {
            Type::And(a, b) => {
                let (wa, wb) = (self.widen_union_without_null(a)?, self.widen_union_without_null(b)?);
                if (wa, wb) == (a, b) { t } else { self.u.intern_type(Type::And(wa, wb)) }
            }
            Type::Refined(parent, name, info) => {
                let wide = self.widen_union(parent)?;
                if wide == parent { t } else { self.u.intern_type(Type::Refined(wide, name, info)) }
            }
            Type::Rec(binder, parent) => {
                let wide = self.widen_union(parent)?;
                if wide == parent { t } else { self.u.intern_type(Type::Rec(binder, wide)) }
            }
            Type::Lambda { binder, params, result } => {
                let wide = self.widen_union(result)?;
                if wide == result {
                    t
                } else {
                    self.u.intern_type(Type::Lambda { binder, params, result: wide })
                }
            }
            Type::Or(a, b, soft) => {
                let (wa, wb) = (self.widen_union_without_null(a)?, self.widen_union_without_null(b)?);
                self.complete_named_type_members(wa, wb);
                let union =
                    if soft { self.types().constraining_lub(wa, wb) } else { self.u.lub_as(wa, wb, false) };
                match *self.u.ty(union) {
                    Type::Or(..) if soft => self.types().join(union)?,
                    _ => union,
                }
            }
            Type::Flexible(hi) => {
                let wide = self.widen_union_without_null(hi)?;
                self.u.flexible(wide)
            }
            _ => t,
        })
    }
}

impl TypeOps<'_> {
    /// Drops the `Null` parts of the top-level unions of `t`, widened and dealiased, also inside
    /// intersections and flexible types; `t` itself if there are none (dotty's `stripNull`).
    pub fn strip_null(&mut self, t: TypeId) -> TypeId {
        let widened = self.u.widen(t);
        let w = self.u.dealias(widened);
        let stripped = match *self.u.ty(w) {
            Type::Or(a, b, soft) => {
                let (sa, sb) = (self.strip_null(a), self.strip_null(b));
                match (self.is_null_type(sa), self.is_null_type(sb)) {
                    (_, true) => sa,
                    (true, _) => sb,
                    _ if (sa, sb) == (a, b) => w,
                    _ => self.u.intern_type(Type::Or(sa, sb, soft)),
                }
            }
            Type::And(a, b) => {
                let (sa, sb) = (self.strip_null(a), self.strip_null(b));
                if sa != a && sb != b { self.u.intern_type(Type::And(sa, sb)) } else { w }
            }
            Type::Flexible(hi) => {
                let stripped = self.strip_null(hi);
                self.u.flexible(stripped)
            }
            _ => w,
        };
        if stripped != w { stripped } else { t }
    }

    /// Checks whether `t` is a reference to `Null`, dealiased (dotty's `isNullType`).
    pub fn is_null_type(&mut self, t: TypeId) -> bool {
        let d = self.u.dealias(t);
        self.u.is_null_ref(d)
    }

    /// The join of union `t`, a type variable among its parts taken as its upper bound, as `A` of
    /// `String | A` for `A <: An`; an error where it is not known, or intersects a function class
    /// and `t` refers to type variables.
    fn join(&mut self, t: TypeId) -> Result<TypeId, Refusal> {
        let bounded = self.with_bounds_of_parts(t);
        let joined = self.u.join(bounded).ok_or(Refusal::gap("union widening"))?;
        if !matches!(self.u.ty(joined), Type::And(..)) || !self.u.has_var(t) {
            return Ok(joined);
        }
        let mut parts = vec![joined];
        while let Some(p) = parts.pop() {
            let tycon = match *self.u.ty(p) {
                Type::And(a, b) => {
                    parts.extend([a, b]);
                    continue;
                }
                Type::Applied(tycon, _) => tycon,
                _ => continue,
            };
            if self.u.class_symbol(tycon).is_some_and(|c| self.u.full_name(c).starts_with("scala.Function")) {
                return Err(Refusal::gap("union widening to a function class"));
            }
        }
        Ok(joined)
    }

    /// Replaces each part of soft union `t` that is a type variable by its upper bound.
    fn with_bounds_of_parts(&mut self, t: TypeId) -> TypeId {
        match *self.u.ty(t) {
            Type::Or(a, b, soft) if self.u.has_var(t) => {
                let (a, b) = (self.with_bounds_of_parts(a), self.with_bounds_of_parts(b));
                self.u.union(a, b, soft)
            }
            _ => open_upper_bound(self, t, &mut Vec::new()).unwrap_or(t),
        }
    }

    /// The soft least upper bound of `a` and `b`, the parts of either that conform to a part of
    /// the other dropped, type variables constrained to make them conform (dotty's `lub` with
    /// `canConstrain`).
    fn constraining_lub(&mut self, a: TypeId, b: TypeId) -> TypeId {
        if self.is_fully_defined(a) && self.is_fully_defined(b) {
            return self.u.lub(a, b);
        }
        let (fa, fb) = (self.union_parts(a), self.union_parts(b));
        let fb: Vec<TypeId> =
            fb.into_iter().filter(|&x| !fa.iter().any(|&y| self.conforms_or_undo(x, y))).collect();
        let fa: Vec<TypeId> =
            fa.into_iter().filter(|&x| !fb.iter().any(|&y| self.conforms_or_undo(x, y))).collect();
        let parts = [fa, fb].concat();
        let first = parts[0];
        parts[1..].iter().fold(first, |acc, &p| self.u.union(acc, p, true))
    }

    fn union_parts(&self, t: TypeId) -> Vec<TypeId> {
        match *self.u.ty(t) {
            Type::Or(a, b, _) => [self.union_parts(a), self.union_parts(b)].concat(),
            _ => vec![t],
        }
    }
}
