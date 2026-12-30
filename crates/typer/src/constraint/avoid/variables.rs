// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//! Variables in avoided types: those nested more deeply than the avoidance and type members
//! selected on open ones.

use super::super::{At, Constraint};
use crate::typer::avoid::is_path;
use tasty::{Kind, SymbolId, Type, TypeId, TypeVars, Universe, VarId};

impl Constraint {
    /// Gives a variable made `at` above `x`, nested more deeply: the one an earlier call gave if
    /// it still bounds `x`, as where adding it compares `x` with the same type again, else a fresh
    /// one (dotty's `legalVar` at a positive variance with its `findParam`).
    pub fn above_at(&mut self, u: &mut Universe, x: VarId, at: At) -> Option<TypeId> {
        let given = self.avoided_above.get(&x.0).cloned().unwrap_or_default();
        let bounding = self.open_parts(u, self.vars[x.0 as usize].hi, false);
        let reused = bounding
            .into_iter()
            .find(|&w| given.contains(&w) && self.vars[w.0 as usize].at.nesting <= at.nesting);
        if let Some(w) = reused {
            return Some(u.intern_type(Type::Var(w)));
        }
        let above = self.fresh_at(u, at);
        self.avoided_above.entry(x.0).or_default().extend(u.var(above));
        self.add_upper(u, x, above).then_some(above)
    }

    /// A variable made `at` below `x`, nested more deeply: the one an earlier call gave if it is
    /// `x`'s lower bound, else a fresh one (dotty's `legalVar` at a negative variance).
    pub fn below_at(&mut self, u: &mut Universe, x: VarId, at: At) -> Option<TypeId> {
        let lo = self.vars[x.0 as usize].lo;
        if let Some(w) = u.var(lo)
            && self.vars[w.0 as usize].instance.is_none()
            && self.vars[w.0 as usize].at.nesting <= at.nesting
        {
            return Some(lo);
        }
        let below = self.fresh_at(u, at);
        self.add_lower(u, x, below).then_some(below)
    }

    /// Records in `v`'s entry the oldest local symbol defined after `v` that `raw`, a lower bound
    /// adding avoided, refers to with its singleton type widened: `x` of `x.A`, none of `y.type`
    /// with `y: Int` (dotty adds such a bound again widened). The caller passes only a bound
    /// that its avoided form does not absorb under untrusted bounds: `x.A >: Int | M <: Int & M`,
    /// not `Raw[body.R]` avoided as `Raw[?]` (dotty's `lo | bound` in `addOneBound`).
    pub fn note_avoided(&mut self, u: &Universe, v: VarId, raw: TypeId) {
        let i = v.0 as usize;
        let at = self.vars[i].at;
        let mut oldest = self.vars[i].avoided;
        u.for_each_part(raw, &mut |u, part| {
            if let Type::Sym(_, s) = *u.ty(part)
                && self.is_local_since(u, s, at)
                && oldest.is_none_or(|o| s.0 < o.0)
            {
                oldest = Some(s);
            }
        });
        if oldest != self.vars[i].avoided {
            self.log_change(i);
            self.vars[i].avoided = oldest;
        }
    }

    /// Whether a lower bound of `v` referred to one of `syms` as the oldest local symbol it had
    /// to avoid.
    pub fn avoided_one_of(&self, v: VarId, syms: &[SymbolId]) -> bool {
        self.vars[v.0 as usize].avoided.is_some_and(|s| syms.contains(&s))
    }

    /// Gives type member `t` of an open variable that stands for a parameter in a dependent result,
    /// applied or not, selected on the argument, a path, that is the variable's lower bound: `k.T`
    /// for `?k.T` with `?k >: k.type`; `None` for another type.
    pub fn member_of_argument(&self, u: &mut Universe, t: TypeId) -> Option<TypeId> {
        if let Type::Applied(tycon, args) = *u.ty(t) {
            let tycon = self.member_of_argument(u, tycon)?;
            return Some(u.intern_type(Type::Applied(tycon, args)));
        }
        let Type::Sym(Some(pre), s) = *u.ty(t) else { return None };
        if u.symbol(s).kind != Kind::Type || !self.is_open_var(u, pre) {
            return None;
        }
        let argument = self.vars[u.var(pre)?.0 as usize].lo;
        is_path(u, argument).then(|| u.intern_type(Type::Sym(Some(argument), s)))
    }

    /// Tells whether `t` is a type member selected on a variable without instance.
    pub fn selects_on_open_var(&self, u: &Universe, t: TypeId) -> bool {
        matches!(*u.ty(t), Type::Sym(Some(pre), _) if self.is_open_var(u, pre))
    }
}
