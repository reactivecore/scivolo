// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Instances of type variables in the parameter types of a function value's expected type,
//! improved by fresh variables for their bottom types (dotty's `IsFullyDefinedAccumulator.improve`
//! under the `canImprove` of `typedFunctionValue`).

use super::{Refusal, Typer};
use tasty::{ANY, NOTHING, Type, TypeId, TypeVars, VarId};

impl Typer<'_> {
    /// Instantiates `v` from below to its fully defined instance with each covariant `Nothing`
    /// replaced by a fresh variable, if there is one and the result is below its upper bound, and
    /// tells whether it did. `xs.foldLeft(Nil)((ys, y) => y :: ys)` so types `ys` as `List[?]`, not
    /// `List[Nothing]`.
    pub fn instantiate_improved(&mut self, v: VarId) -> Result<bool, Refusal> {
        let inst = self.instance_type(v, (true, true))?;
        if !self.is_fully_defined(inst) {
            return Ok(false);
        }

        let better = self.bottoms_freshened(inst);
        let (mark, hi) = (self.constraint.mark(), self.constraint.bounds(v).1);
        if better == inst || !self.conforms(better, hi) {
            self.constraint.rollback(mark);
            return Ok(false);
        }
        self.constraint.instantiate(v, better);
        Ok(true)
    }

    /// `t` with each `Nothing` in a covariant position, not under a contravariant or invariant
    /// one, replaced by a fresh variable instantiated from below; arguments of higher-kinded type
    /// parameters kept.
    fn bottoms_freshened(&mut self, t: TypeId) -> TypeId {
        let nothing = self.u.defn().nothing;
        let sym = match *self.u.ty(t) {
            Type::TypeRef(..) | Type::Sym(..) => self.u.referenced(t),
            Type::TermRef(..) => self.u.sym_of(t),
            _ => None,
        };
        if t == NOTHING || sym == Some(nothing) {
            return self.constraint.fresh_bottom_bounded(self.u);
        }
        if let Some(s) = sym {
            let widened = match self.u.is_type_symbol(s) {
                true if self.u.is_module_class(s) => {
                    let parents = self.u.parents(s);
                    let kept: Vec<TypeId> =
                        parents.into_iter().filter(|&p| !self.is_transparent(p, false)).collect();
                    kept.into_iter().fold(ANY, |a, p| self.u.glb(a, p))
                }
                true => return t,
                false => self.u.widen(t),
            };
            let improved = self.bottoms_freshened(widened);
            return if improved != widened { improved } else { t };
        }
        match *self.u.ty(t) {
            Type::Applied(tycon, args) => {
                let args = self.u.types_of(args).to_vec();
                let variances = self.u.constructor_variances(tycon);
                let params = self.u.class_symbol(tycon).map(|c| self.u.type_params(c)).unwrap_or_default();
                let mapped: Vec<TypeId> = (args.iter().enumerate())
                    .map(|(i, &a)| {
                        let higher_kinded = params.get(i).is_some_and(|&p| {
                            let info = self.u.info(p);
                            self.u.bounds(info).is_some_and(|(_, hi)| self.u.lambda(hi).is_some())
                        });
                        match variances.get(i) {
                            Some(&1) if !higher_kinded => self.bottoms_freshened(a),
                            _ => a,
                        }
                    })
                    .collect();
                if mapped == args {
                    return t;
                }
                let args = self.u.intern_types(&mapped);
                self.u.intern_type(Type::Applied(tycon, args))
            }
            Type::Or(a, b, soft) => {
                let (x, y) = (self.bottoms_freshened(a), self.bottoms_freshened(b));
                if (x, y) == (a, b) { t } else { self.u.intern_type(Type::Or(x, y, soft)) }
            }
            Type::And(a, b) => {
                let (x, y) = (self.bottoms_freshened(a), self.bottoms_freshened(b));
                if (x, y) == (a, b) { t } else { self.u.intern_type(Type::And(x, y)) }
            }
            _ => t,
        }
    }
}
