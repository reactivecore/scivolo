// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/ConstraintHandling.scala
//   compiler/src/dotty/tools/dotc/typer/Inferencing.scala
//! Substituting the instances of type variables.

use super::skolem_unions::map_union_parts;
use super::type_ops::TypeOps;
use crate::constraint::Constraint;
use tasty::{Kind, Type, TypeId, TypeVars, Universe};

/// `t` with the type variables that have instances in `constraint` replaced by them once, a
/// skolem keeping its identity and, of a union, equal parts; with `keep`, a variable applied to arguments whose instance is a
/// type lambda stays, its arguments substituted. A value selected on a path that changes is the
/// member of its name there, as `c.in` for `?A.in` and `?A := c.type`.
fn substituted(u: &mut Universe, c: &Constraint, t: TypeId, changed: &mut bool, keep: bool) -> TypeId {
    u.map_type(t, &mut |u, part| {
        let node = *u.ty(part);
        match node {
            Type::Var(v) => c.instance(v).inspect(|_| *changed = true),
            Type::Skolem(b, info) => {
                let info = map_union_parts(u, info, &mut |u, x| substituted(u, c, x, changed, keep));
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
            Type::Sym(Some(prefix), s) if u.symbol(s).kind == Kind::Val && u.has_var(prefix) => {
                let on = substituted(u, c, prefix, changed, keep);
                let s = if on == prefix { s } else { u.reselected(on, s) };
                Some(u.intern_type(Type::Sym(Some(on), s)))
            }
            Type::TermRef(prefix, name) if u.has_var(prefix) => {
                let on = substituted(u, c, prefix, changed, keep);
                let by_name = u.intern_type(Type::TermRef(on, name));
                let member = if u.has_var(on) { None } else { u.resolve_ref(by_name) };
                Some(member.map_or(by_name, |s| u.intern_type(Type::Sym(Some(on), s))))
            }
            _ => None,
        }
    })
}

/// The most rounds of substituting instances that `zonked` runs: an instance refers to variables
/// instantiated in turn, as deep as the nesting of the calls that inferred them.
pub const MAX_INSTANCE_ROUNDS: usize = 256;

/// `t` with instantiated type variables replaced by their instances, normalized; with `keep`, an
/// application of a variable instantiated to a type lambda unreduced.
pub fn zonked(u: &mut Universe, c: &Constraint, t: TypeId, keep: bool) -> TypeId {
    zonked_within(u, c, t, keep, 0)
}

/// `zonked` within `depth` instances. The type arguments of a class are zonked one by one: the
/// class stays whatever they become.
fn zonked_within(u: &mut Universe, c: &Constraint, t: TypeId, keep: bool, depth: usize) -> TypeId {
    if let Some(v) = u.var(t)
        && depth < MAX_INSTANCE_ROUNDS
    {
        return c.instance(v).map_or(t, |inst| zonked_within(u, c, inst, keep, depth + 1));
    }
    if let Some(applied) = u.class_args(t) {
        return u.map_class_args(t, applied, &mut |u, a| zonked_within(u, c, a, keep, depth));
    }
    match reduced_application(u, c, t) {
        Some(reduced) if !keep && depth < MAX_INSTANCE_ROUNDS => {
            zonked_within(u, c, reduced, keep, depth + 1)
        }
        _ => zonked_in_rounds(u, c, t, keep),
    }
}

/// Reduces `t`, the application of a type variable instantiated to a class or to a type lambda of
/// one, as `?F[A]` for `?F := [X] =>> (Int, X)` to `(Int, A)`.
pub fn reduced_application(u: &mut Universe, c: &Constraint, t: TypeId) -> Option<TypeId> {
    let Type::Applied(tycon, args) = *u.ty(t) else { return None };
    let mut inst = c.instance(u.var(tycon)?)?;
    for _ in 0..MAX_INSTANCE_ROUNDS {
        let Some(next) = u.var(inst).and_then(|v| c.instance(v)) else { break };
        inst = next;
    }
    let of_class = match u.lambda(inst).map(|l| l.result) {
        Some(body) => u.class_args(body).is_some() && is_of_classes(u, body),
        None => u.is_class_by_path(inst) && !u.is_nothing_ref(inst),
    };
    if !of_class {
        return None;
    }
    let args = u.types_of(args).to_vec();
    let applied = u.intern_applied(inst, &args);
    Some(u.beta_reduced(applied))
}

/// Tells whether `t` consists of classes, applied to arguments, parameters and type variables.
fn is_of_classes(u: &Universe, t: TypeId) -> bool {
    match u.class_args(t) {
        Some((_, args)) => u.types_of(args).iter().all(|&a| is_of_classes(u, a)),
        None => matches!(u.ty(t), Type::Param(..) | Type::Local(..) | Type::Var(_)) || u.is_class_by_path(t),
    }
}

fn zonked_in_rounds(u: &mut Universe, c: &Constraint, mut t: TypeId, keep: bool) -> TypeId {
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

#[cfg(test)]
mod tests {
    use super::*;
    use tasty::{ANY, NOTHING, Symbol};

    /// The class `name` without prefix.
    fn class(u: &mut Universe, name: &str) -> TypeId {
        let s = u.define(Symbol {
            name: name.into(),
            kind: Kind::Class,
            owner: None,
            flags: Default::default(),
            target: None,
            is_extern: false,
            name_kind: Default::default(),
            decls: Vec::new(),
            tree: None,
        });
        u.intern_type(Type::Sym(None, s))
    }

    #[test]
    fn a_type_zonked_by_its_arguments_is_the_one_zonked_in_rounds() {
        let (mut c, mut u) = (Constraint::default(), Universe::empty());
        let u = &mut u;
        let (pair, list) = (class(u, "Pair"), class(u, "List"));
        let [a, b, f, g, open]: [TypeId; 5] = std::array::from_fn(|_| c.fresh(u));
        let binder = u.fresh_binder();
        let x = u.intern_type(Type::Param(binder, 0));
        let body = u.intern_applied(pair, &[b, x]);
        let bounds = u.intern_type(Type::Bounds(NOTHING, ANY));
        let name = u.intern_name("X");
        let params = u.intern_params(&[(name, bounds)]);
        let lambda = u.intern_type(Type::Lambda { binder, params, result: body });
        let of_open = u.intern_applied(list, &[open]);
        for (v, inst) in [(a, of_open), (b, a), (f, lambda), (g, list)] {
            let v = u.var(v).expect("a variable");
            c.instantiate(v, inst);
        }

        let (f_a, g_b) = (u.intern_applied(f, &[a]), u.intern_applied(g, &[b]));
        let t = u.intern_applied(pair, &[f_a, g_b]);
        let list_of = u.intern_applied(list, &[of_open]);
        let both = u.intern_applied(pair, &[of_open, of_open]);
        let expected = u.intern_applied(pair, &[both, list_of]);
        assert_eq!(zonked(u, &c, t, false), expected);
        assert_eq!(zonked_in_rounds(u, &c, t, false), expected);
        assert_eq!(zonked(u, &c, t, true), zonked_in_rounds(u, &c, t, true));
    }
}
