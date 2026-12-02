// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/TypeTestsCasts.scala
//! Whether a value's type determines the type arguments of a type it is tested for (dotty's
//! `typeArgsDeterminable`).

use super::Typer;
use tasty::tags::{FINAL, TRAIT};
use tasty::{ANY, NOTHING, Type, TypeId, TypeVars};

impl Typer<'_> {
    /// Determines whether each value of type `x` that is an instance of the class of applied
    /// class type `p` has type `p`: the class applied to fresh variables bounded as its type
    /// parameters, constrained by matching `x` (all arguments of a class's base types, only the
    /// invariant ones of a trait's) and maximized (a covariant variable from above, a
    /// contravariant one from below, an invariant one from above if its upper bound conforms to
    /// its lower one or is a final class, else as a wildcard of its bounds), conforms to `p` (dotty's `typeArgsDeterminable`). True where
    /// `p`'s constructor is no class.
    pub fn type_args_determinable(&mut self, x: TypeId, p: TypeId) -> bool {
        let Some((tycon, arity)) = self.u.applied(p).map(|(c, a)| (c, a.len())) else { return true };
        if self.is_abstract_type(tycon) {
            return true;
        }
        let Some(class) = self.u.class_symbol(tycon) else { return true };
        let params = self.u.type_params(class);
        if params.len() != arity {
            return true;
        }
        let (mark, gadt_mark) = (self.constraint.mark(), self.u.gadt().mark());

        let vars: Vec<TypeId> = params.iter().map(|_| self.constraint.fresh(self.u)).collect();
        let subst = |u: &mut tasty::Universe, t: TypeId| {
            u.map_type(t, &mut |u, x| {
                let Some((None, s)) = u.sym_ref(x) else { return None };
                params.iter().position(|&b| b == s).map(|i| vars[i])
            })
        };
        for (&s, &v) in params.iter().zip(&vars) {
            let info = self.u.info(s);
            let (lo, hi) = self.u.bounds(info).unwrap_or((NOTHING, ANY));
            let (lo, hi) = (subst(self.u, lo), subst(self.u, hi));
            self.constraint.declare(self.u, v, lo, hi);
        }
        let list = self.u.intern_types(&vars);
        let p1 = self.u.intern_type(Type::Applied(tycon, list));
        let trait_ = self.u.symbol(class).flags.has(TRAIT);
        let forced = std::mem::replace(&mut self.gadt.force_invariant_refinement, !trait_);
        self.constrain_pattern_type(p1, x);
        self.gadt.force_invariant_refinement = forced;

        let mut args = Vec::with_capacity(vars.len());
        for (&s, &v) in params.iter().zip(&vars) {
            let var = self.u.var(v).expect("a fresh variable");
            let (lo, hi) = self.constraint.bounds(var);
            let (lo, hi) = (self.zonk(lo), self.zonk(hi));
            args.push(match self.u.symbol(s).variance() {
                _ if self.constraint.instance(var).is_some() => self.zonk(v),
                1 => hi,
                -1 => lo,
                _ if lo == hi || self.u.is_subtype(hi, lo) || self.is_final_class(hi) => hi,
                _ => self.u.intern_type(Type::Bounds(lo, hi)),
            });
        }
        self.constraint.rollback(mark);
        self.u.gadt_mut().rollback(gadt_mark);
        if args.iter().any(|&a| self.types().has_type_var(a)) {
            return true;
        }

        let list = self.u.intern_types(&args);
        let maximized = self.u.intern_type(Type::Applied(tycon, list));
        self.u.is_subtype(maximized, p)
    }

    /// Whether the class of `t` is final.
    fn is_final_class(&mut self, t: TypeId) -> bool {
        self.u.class_symbol(t).is_some_and(|c| self.u.symbol(c).flags.has(FINAL))
    }
}
