// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/TypeOps.scala
//! Approximating the instance types of type variables.

use super::Avoid;
use crate::typer::Typer;
use crate::typer::approx::{self, Approx};
use tasty::{Type, TypeId, TypeVars, VarId};

impl Avoid<'_> {
    /// Uninstantiated type variable `tpe` replaced by its instance type if avoiding changes that
    /// type (dotty's `avoid` of a `TypeVar`).
    pub fn var(self, t: &mut Typer, tpe: TypeId, var: VarId, v: i8) -> Option<Approx> {
        if let Some(inst) = t.constraint.instance(var) {
            return self.at(t, inst, v);
        }
        if self.in_var_bound {
            return Some(Approx::Exact(tpe));
        }
        let (lo, hi) = t.constraint.bounds(var);
        let from_below = v > 0 || v == 0 && t.constraint.has_lower_bound(var, lo);
        let bound = match t.instance_type(var, (from_below, false)) {
            Ok(inst) => inst,
            Err(_) => t.zonk(if from_below { lo } else { hi }),
        };
        let mapped = match from_below {
            true => self.lower(t, bound, v)?,
            false => Avoid { in_var_bound: true, ..self }.at(t, bound, v)?,
        };
        Some(if mapped == Approx::Exact(bound) { Approx::Exact(tpe) } else { mapped })
    }

    /// Approximates `bound`, the instance type of a variable from below, the variables among the parts
    /// of a union replaced as `var` does, as `?A` for `?T >: ?A` by its lower bound.
    fn lower(self, t: &mut Typer, bound: TypeId, v: i8) -> Option<Approx> {
        match *t.u.ty(bound) {
            Type::Var(_) => self.at(t, bound, v),
            Type::Or(x, y, _) => {
                let parts = [self.lower(t, x, v)?, self.lower(t, y, v)?];
                Some(approx::and_or(t.u, bound, parts, v))
            }
            _ => Avoid { in_var_bound: true, ..self }.at(t, bound, v),
        }
    }
}
