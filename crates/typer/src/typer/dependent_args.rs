// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//! The variables approximating a dependent method's parameters in its expected result,
//! constrained by the arguments (dotty's `constrainIfDependentParamRef`), and the members of
//! instantiated variables.

use super::stability::{is_stable_member, is_stable_path};
use super::zonk::zonked;
use super::{Refusal, Typer};
use tasty::{SymbolId, Type, TypeId, TypeVars, VarId};

impl Typer<'_> {
    /// Constrains each pending variable of `approx_vars`, which approximated a parameter in the
    /// expected result of an application (`result_type_approx`), from below by its argument as a
    /// singleton: `singletons`, what the result substituted, else the argument's type `args` if
    /// stable, else a skolem of it. An argument local to a variable whose bounds refer to the
    /// approximation, directly or through other variables, is avoided in those bounds, as dotty
    /// does by a variable above the approximation (`legalVar`). Where it cannot be, the variables
    /// in the argument's type are instantiated first, as the `T` of `S { type St = T }` for
    /// `nI(q({ val z = 1; of(z) }))` (dotty's `recover` in `adaptToSubType`); refused where that
    /// does not do either.
    pub fn constrain_approx_vars(
        &mut self,
        approx_vars: &[TypeId],
        (singletons, args): (&[TypeId], &[TypeId]),
    ) -> Result<(), Refusal> {
        for (&var, (&s, &arg)) in approx_vars.iter().zip(singletons.iter().zip(args)) {
            let Some(v) = self.u.var(var).filter(|&v| self.constraint.is_pending(v)) else { continue };
            if self.is_unstable_selection(arg) {
                continue;
            }
            let singleton = match s != arg || is_stable_path(self.u, arg) {
                true => s,
                false => {
                    let widened = self.u.widen(arg);
                    self.u.fresh_skolem(widened)
                }
            };
            if self.bounded_by_argument(v, singleton) {
                continue;
            }

            let widened = self.u.widen(singleton);
            self.fully_defined(widened)?;
            let defined = self.zonk(singleton);
            if !self.bounded_by_argument(v, defined) {
                return Err(Refusal::gap("local type escaping through a type variable"));
            }
        }
        Ok(())
    }

    /// Checks whether `t` selects a stable member on a value that has no stable path, as
    /// `Hold(1).e` for `val e`: no singleton, which dotty's `widenIfUnstable` keeps as it is.
    fn is_unstable_selection(&mut self, t: TypeId) -> bool {
        let Type::Sym(Some(_), s) = *self.u.ty(t) else { return false };
        self.u.symbol(s).kind.is_term() && is_stable_member(self.u, s) && !is_stable_path(self.u, t)
    }

    /// Constrains `v`, approximating a parameter, from below by argument `singleton`, and avoids an
    /// argument local to a variable whose bounds refer to `v` in those bounds; `false`, with the
    /// constraint as it was, if a local value would escape.
    fn bounded_by_argument(&mut self, v: VarId, singleton: TypeId) -> bool {
        let escaped = self.constraint.escaped();
        let bounded = self.constraining(|t| {
            let escaping = t.escapes_through(v, singleton);
            let var = t.u.intern_type(Type::Var(v));
            t.u.is_subtype_in(singleton, var, &mut t.constraint);
            let avoided = escaping.into_iter().all(|w| {
                let w = t.u.intern_type(Type::Var(w));
                t.constraint.avoid_in_bounds(t.u, w)
            });
            (avoided && t.constraint.escaped() == escaped).then_some(())
        });
        bounded.is_some()
    }

    /// The pending variables other than `v` made before a value `singleton` refers to whose
    /// bounds refer to `v`, directly or through other pending variables.
    fn escapes_through(&mut self, v: VarId, singleton: TypeId) -> Vec<VarId> {
        let mut locals: Vec<SymbolId> = Vec::new();
        self.u.map_type(singleton, &mut |u, part| match *u.ty(part) {
            Type::Sym(_, s) if u.symbol(s).kind.is_term() => {
                locals.push(s);
                None
            }
            Type::Skolem(..) => Some(part),
            _ => None,
        });

        let pending: Vec<VarId> = self.constraint.pending_from(0).collect();
        let mut reaching = vec![v];
        let mut grown = true;
        while grown {
            grown = false;
            for &w in &pending {
                if !reaching.contains(&w) && self.bounds_refer(w, &reaching) {
                    reaching.push(w);
                    grown = true;
                }
            }
        }
        reaching.retain(|&w| w != v && locals.iter().any(|&s| !self.constraint.made_after(w, s)));
        reaching
    }

    /// Replaces in `t` each type member of an instantiated variable that a refinement of the
    /// variable's instance aliases by the alias (dotty's `simplify` of a selection on an
    /// instantiated `TypeVar`, `derivedSelect` with `lookupRefined`), dealiased if `dealiased`.
    pub fn with_refined_var_members(&mut self, t: TypeId, dealiased: bool) -> TypeId {
        let c = &self.constraint;
        self.u.map_type(t, &mut |u, part| {
            let Some((Some(pre), s)) = u.sym_ref(part) else { return None };
            let inst = zonked(u, c, c.instance(u.var(pre)?)?, false);
            if !matches!(u.ty(inst), Type::Skolem(..) | Type::Refined(..)) {
                return None;
            }
            let alias = u.refinement_info(inst, s).and_then(|i| u.type_alias(i))?;
            Some(if dealiased { u.dealias(alias) } else { alias })
        })
    }

    /// Whether a bound of variable `w` refers to one of `vars`.
    fn bounds_refer(&mut self, w: VarId, vars: &[VarId]) -> bool {
        let (lo, hi) = self.constraint.bounds(w);
        [lo, hi].into_iter().any(|b| {
            let b = self.zonk(b);
            self.u.any_part(b, &mut |u, part| u.var(part).is_some_and(|x| vars.contains(&x)))
        })
    }
}
