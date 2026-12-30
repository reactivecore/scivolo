// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//! Bounds without the parameters of the type lambdas being compared (dotty's
//! `avoidLambdaParams`).

use crate::typer::approx::{self, Approx};
use tasty::{ANY, NOTHING, Type, TypeId, Universe};

/// Bound `t` of a variable, a lower one if `from_below`, with each parameter of the compared
/// type lambdas and polymorphic method types approximated by its bounds: `List[A]` by `List[Int]` as
/// a lower bound for the `A` of `[A <: Int] => A => List[A]`, `Set[A]` by `Set[? <: Int]`, a bound
/// that refers to another one, as in `[A <: Int, B <: A]`, approximated too; `None` for a parameter
/// within its own bound, as in `[A <: Comparable[A]] => A => A`.
pub fn avoid_lambda_params(u: &mut Universe, t: TypeId, from_below: bool) -> Option<TypeId> {
    if !refers_to_compared(u, t) {
        return Some(t);
    }
    let v = if from_below { 1 } else { -1 };
    Some(approx_at(u, t, v, &mut Vec::new())?.hi())
}

fn refers_to_compared(u: &Universe, t: TypeId) -> bool {
    u.any_part(t, &mut |u, x| matches!(u.param_ref(x), Some((b, _)) if b.0 == Universe::COMPARED_BINDERS))
}

/// Approximates `t` at variance `v` within the bounds of the parameters `open`; `None` for one of
/// `open`, or a kind of type not supported.
fn approx_at(u: &mut Universe, t: TypeId, v: i8, open: &mut Vec<TypeId>) -> Option<Approx> {
    if !refers_to_compared(u, t) {
        return Some(Approx::Exact(t));
    }
    match *u.ty(t) {
        Type::Param(..) => {
            let (lo, hi) = u.compared_param_bounds(t).unwrap_or((NOTHING, ANY));
            if open.contains(&t) {
                return None;
            }
            open.push(t);
            let lo = if v <= 0 { approx_at(u, lo, -1, open).map(|a| a.lo()) } else { Some(lo) };
            let hi = if v >= 0 { approx_at(u, hi, 1, open).map(|a| a.hi()) } else { Some(hi) };
            open.pop();
            Some(approx::range(u, Approx::Exact(lo?), Approx::Exact(hi?), v))
        }
        Type::Applied(tycon, args) => {
            let c = approx_at(u, tycon, v, open)?;
            let args = u.types_of(args).to_vec();
            let variances = u.tycon_variances(tycon, args.len());
            let mut mapped = Vec::with_capacity(args.len());
            for (&arg, &pv) in args.iter().zip(&variances) {
                let av = u.arg_variance(arg, pv, v);
                mapped.push(approx_at(u, arg, av, open)?);
            }
            Some(approx::applied(u, c, &mapped, &variances, v))
        }
        Type::Bounds(lo, hi) => {
            let (lo, hi) = (approx_at(u, lo, -v, open)?, approx_at(u, hi, v, open)?);
            Some(approx::bounds(u, lo, hi, v))
        }
        Type::And(x, y) | Type::Or(x, y, _) => {
            let parts = [approx_at(u, x, v, open)?, approx_at(u, y, v, open)?];
            Some(approx::and_or(u, t, parts, v))
        }
        _ => None,
    }
}
