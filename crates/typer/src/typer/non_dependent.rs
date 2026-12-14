// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! A method's result type without its parameters.

use crate::defn::type_ref;
use names::nme;
use tasty::approx::{self, Approx};
use tasty::{Binder, NOTHING, Type, TypeId, Universe};

/// Determines the type of the parameter a type refers to, if it refers to one.
pub type ParamType<'a> = dyn Fn(&mut Universe, TypeId) -> Option<TypeId> + 'a;

/// Approximates `t`, the result type of a method whose parameters `param` knows, from above by a
/// type that does not refer to them: `Cell[x.type]` by `Cell[? <: A]` for `x: A`, `x.T` by the
/// alias or the bounds of `T` in `A`, a capture set naming `x` by `^` covariantly and `^{}`
/// contravariantly; another annotation naming `x` is dropped. If `t` depends on them, references to
/// the parameters of methods in `t` are approximated too: `R { def m(y: A): (x.T, y.T) }` by
/// `R { def m(y: A): (A#T, A#T) }` (dotty's `nonDependentResultApprox`, upstream bug 73).
pub fn non_dependent_approx(u: &mut Universe, t: TypeId, param: &ParamType<'_>) -> TypeId {
    let inner = depends(u, t, param).then(Vec::new);
    NonDependent { param, inner }.approximated(u, t, 1).hi()
}

/// Determines whether `t` refers to a parameter `param` knows other than in the prefix of an alias
/// that does not (dotty's `isResultDependent`).
fn depends(u: &mut Universe, t: TypeId, param: &ParamType<'_>) -> bool {
    if param(u, t).is_some() {
        return true;
    }
    if matches!(u.ty(t), Type::Sym(Some(_), _) | Type::TypeRef(..)) {
        let alias = u.dealias_step(t);
        if alias != t {
            return depends(u, alias, param);
        }
    }
    let annot = u.annotated(t).map(|(_, annot)| annot);
    let parts: Vec<TypeId> = u.parts(t).chain(annot).chain(u.mapped_annotation_parts(t)).collect();
    parts.into_iter().any(|x| depends(u, x, param))
}

/// The map of `non_dependent_approx`.
struct NonDependent<'a> {
    param: &'a ParamType<'a>,
    /// The binders and parameter types of the methods entered in the type; `None` if references to
    /// their parameters are kept.
    inner: Option<Vec<(Binder, Vec<TypeId>)>>,
}

impl NonDependent<'_> {
    fn approximated(&mut self, u: &mut Universe, t: TypeId, v: i8) -> Approx {
        if let Some(info) = (self.param)(u, t).or_else(|| self.inner_param(u, t)) {
            let hi = self.approximated(u, info, 1);
            return approx::range(u, Approx::Exact(NOTHING), hi, v);
        }
        if let Some((parent, annot)) = u.annotated(t) {
            let parts = [vec![annot], u.mapped_annotation_parts(t)].concat();
            let names_param =
                parts.into_iter().any(|part| u.any_part_mut(part, &mut |u, x| (self.param)(u, x).is_some()));
            if names_param {
                let parent = self.approximated(u, parent, v);
                return if u.is_capture_set(annot) { any_capture_set(u, parent, v) } else { parent };
            }
        }

        let t = self.entered(u, t);
        approx::map_over(u, t, v, &mut |u, x, v| self.approximated(u, x, v))
    }

    /// Records method type `t` in `inner`, and gives it with the references to its parameters'
    /// symbols as parameter references; any other type, or if such references are kept, as it is.
    fn entered(&mut self, u: &mut Universe, t: TypeId) -> TypeId {
        let Some(inner) = &mut self.inner else { return t };
        let Some(m) = u.method(t) else { return t };
        let (binder, params, result) = (m.binder, m.params.to_vec(), m.result);
        let (implicit, contextual) = (m.implicit, m.contextual);

        inner.push((binder, params.iter().map(|&(_, p)| p).collect()));
        let result = u.param_syms_as_refs(result, &params, binder);
        u.intern_method(binder, &params, result, implicit, contextual)
    }

    /// Determines the type of the parameter of a method in `inner` that `t` refers to.
    fn inner_param(&self, u: &Universe, t: TypeId) -> Option<TypeId> {
        let (binder, i) = u.param_ref(t)?;
        let (_, params) = self.inner.as_ref()?.iter().find(|(b, _)| *b == binder)?;
        params.get(i as usize).copied()
    }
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
