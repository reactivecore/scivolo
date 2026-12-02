// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//! Substituting the instances of type variables.

use super::type_ops::TypeOps;
use crate::constraint::Constraint;
use tasty::{Kind, Type, TypeId, TypeVars, Universe};

/// `t` with the type variables that have instances in `constraint` replaced by them once, a
/// skolem keeping its identity, a class type parameter selected on a prefix that changed by the
/// argument other than a wildcard the new prefix gives it (dotty's `derivedSelect`); with
/// `keep`, a variable applied to arguments whose instance is a type lambda stays, its arguments
/// substituted.
fn substituted(u: &mut Universe, c: &Constraint, t: TypeId, changed: &mut bool, keep: bool) -> TypeId {
    u.map_type(t, &mut |u, part| {
        let node = *u.ty(part);
        match node {
            Type::Var(v) => c.instance(v).inspect(|_| *changed = true),
            Type::Sym(Some(p), s) if u.symbol(s).kind == Kind::TypeParam => {
                let mut prefix_changed = false;
                let pre = substituted(u, c, p, &mut prefix_changed, keep);
                if !prefix_changed {
                    return Some(part);
                }
                *changed = true;
                let arg = u.arg_for_param(pre, s).filter(|&a| u.bounds(a).is_none());
                Some(arg.unwrap_or_else(|| u.intern_type(Type::Sym(Some(pre), s))))
            }
            Type::Skolem(b, info) => {
                let info = substituted(u, c, info, changed, keep);
                Some(u.intern_type(Type::Skolem(b, info)))
            }
            Type::Applied(tycon, args) if keep && lambda_instance(u, c, tycon).is_some() => {
                let args: Vec<_> = u
                    .types_of(args)
                    .to_vec()
                    .into_iter()
                    .map(|a| substituted(u, c, a, changed, keep))
                    .collect();
                Some(u.intern_applied(tycon, &args))
            }
            _ => None,
        }
    })
}

/// The most rounds of substituting instances that `zonked` runs: an instance refers to variables
/// instantiated in turn, as deep as the nesting of the calls that inferred them.
const MAX_INSTANCE_ROUNDS: usize = 256;

/// `t` with instantiated type variables replaced by their instances, normalized; with `keep`, an
/// application of a variable instantiated to a type lambda unreduced.
pub fn zonked(u: &mut Universe, c: &Constraint, mut t: TypeId, keep: bool) -> TypeId {
    for _ in 0..MAX_INSTANCE_ROUNDS {
        let mut changed = false;
        let next = substituted(u, c, t, &mut changed, keep);
        if !changed || next == t {
            break;
        }
        t = next;
    }
    let t = super::seen_from::normalized(u, t);
    if keep { with_lambda_instances(u, c, t) } else { t }
}

/// `t` with each type variable applied to arguments replaced by its instance, a type lambda.
fn with_lambda_instances(u: &mut Universe, c: &Constraint, t: TypeId) -> TypeId {
    u.map_type(t, &mut |u, part| {
        let (tycon, args) = u.applied(part).map(|(tycon, args)| (tycon, args.to_vec()))?;
        let inst = lambda_instance(u, c, tycon)?;
        let args: Vec<_> = args.iter().map(|&a| with_lambda_instances(u, c, a)).collect();
        Some(u.intern_applied(inst, &args))
    })
}

/// The instance of type variable `t`, zonked, if it is a type lambda.
fn lambda_instance(u: &mut Universe, c: &Constraint, t: TypeId) -> Option<TypeId> {
    let v = u.var(t)?;
    let inst = zonked(u, c, c.instance(v)?, false);
    u.lambda(inst).is_some().then_some(inst)
}

impl TypeOps<'_> {
    /// Checks whether `a` conforms to `b` frozen, both zonked, no reference lifted to the `this`
    /// of an enclosing object with opaque types (dotty's test under the root owner).
    pub fn conforms_unlifted(&mut self, a: TypeId, b: TypeId) -> bool {
        let (a, b) = (self.zonk(a), self.zonk(b));
        let owner = self.u.set_comparison_owner(None);
        let ok = self.u.is_subtype(a, b);
        self.u.set_comparison_owner(owner);
        ok
    }

    /// Zonks `t` as `zonk` does, but keeps an application of a type variable instantiated to a
    /// type lambda unreduced (dotty's tree types keep the `TypeVar`).
    pub fn zonk_kept(&mut self, t: TypeId) -> TypeId {
        zonked(self.u, self.constraint, t, true)
    }
}
