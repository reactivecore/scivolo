// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/messages.scala

use super::Typer;
use tasty::{Type, TypeId, TypeVars};

impl Typer<'_> {
    /// Replaces each occurrence of an open type variable in expected type `t` by its upper bound
    /// where it is covariant and by its lower bound where contravariant, as `T => T` is shown as
    /// `Nothing => AnyVal` for `T <: AnyVal` (dotty's `TypeMismatch.reported` map at variance
    /// -1). In other types than applications, intersections and unions, replaces the variables
    /// that occur only covariantly in `t` by their upper bounds; keeps the others.
    pub fn vars_by_reported_bounds(&mut self, t: TypeId) -> TypeId {
        let zonked = self.zonk(t);
        let t = self.reported_bounds(zonked, 1);
        let variances = self.types().occurrence_variances(t);
        let constraint = &self.constraint;
        self.u.map_type(t, &mut |u, part| {
            let var = u.var(part)?;
            (variances.get(&var.0) == Some(&1)).then(|| TypeVars::bounds(constraint, var).1)
        })
    }

    fn reported_bounds(&mut self, t: TypeId, variance: i8) -> TypeId {
        match *self.u.ty(t) {
            Type::Var(v) if variance != 0 && self.constraint.is_pending(v) => {
                let (lo, hi) = TypeVars::bounds(&self.constraint, v);
                if variance > 0 { hi } else { lo }
            }
            Type::Applied(tycon, args) => {
                let n = self.u.types_of(args).len();
                let variances = self.u.tycon_variances(tycon, n);
                let args: Vec<TypeId> = (0..n)
                    .map(|i| {
                        let a = self.u.types_of(args)[i];
                        match self.u.ty(a) {
                            Type::Bounds(..) => a,
                            _ => self.reported_bounds(a, variance * variances[i]),
                        }
                    })
                    .collect();
                self.u.intern_applied(tycon, &args)
            }
            Type::And(a, b) => {
                let (a, b) = (self.reported_bounds(a, variance), self.reported_bounds(b, variance));
                self.u.intern_type(Type::And(a, b))
            }
            Type::Or(a, b, soft) => {
                let (a, b) = (self.reported_bounds(a, variance), self.reported_bounds(b, variance));
                self.u.intern_type(Type::Or(a, b, soft))
            }
            _ => t,
        }
    }
}
