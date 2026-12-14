// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! A method's result type without its parameters.

use crate::defn::type_ref;
use names::nme;
use tasty::approx::{self, Approx};
use tasty::{NOTHING, Type, TypeId, Universe};

/// Determines the type of the parameter a type refers to, if it refers to one.
pub type ParamType<'a> = dyn Fn(&mut Universe, TypeId) -> Option<TypeId> + 'a;

/// Approximates `t`, the result type of a method whose parameters `param` knows, from above by a
/// type that does not refer to them: `Cell[x.type]` by `Cell[? <: A]` for `x: A`, `x.T` by the
/// alias or the bounds of `T` in `A`, a capture set naming `x` by `^` covariantly and `^{}`
/// contravariantly; another annotation naming `x` is dropped (dotty's `nonDependentResultApprox`).
pub fn non_dependent_approx(u: &mut Universe, t: TypeId, param: &ParamType<'_>) -> TypeId {
    approximated(u, t, 1, param).hi()
}

fn approximated(u: &mut Universe, t: TypeId, v: i8, param: &ParamType<'_>) -> Approx {
    if let Some(info) = param(u, t) {
        let hi = approximated(u, info, 1, param);
        return approx::range(u, Approx::Exact(NOTHING), hi, v);
    }
    if let Some((parent, annot)) = u.annotated(t)
        && u.any_part_mut(annot, &mut |u, x| param(u, x).is_some())
    {
        let parent = approximated(u, parent, v, param);
        return if u.is_capture_set(annot) { any_capture_set(u, parent, v) } else { parent };
    }
    approx::map_over(u, t, v, &mut |u, x, v| approximated(u, x, v, param))
}

/// Determines the range between `parent^{}` and `parent^` at variance `v`; `parent` if the
/// annotation classes are not on the class path.
fn any_capture_set(u: &mut Universe, parent: Approx, v: i8) -> Approx {
    let mut class = |name: &str| {
        let package = u.package("scala.annotation")?;
        let class = u.decl(package, name).ok()?.into_iter().find(|&d| u.is_class(d))?;
        Some(type_ref(u, class))
    };
    let (Some(retains), Some(any)) = (class(nme::RETAINS), class(nme::RETAINS_CAP)) else { return parent };
    let none = u.intern_applied(retains, &[NOTHING]);
    let lo = u.intern_type(Type::Annotated(parent.lo(), none));
    let hi = u.intern_type(Type::Annotated(parent.hi(), any));
    approx::range(u, Approx::Exact(lo), Approx::Exact(hi), v)
}
