// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Instantiation of polymorphic methods, bounds checked or added to the constraint.

use super::type_arg_bounds::Violation;
use super::{Refusal, Typer};
use crate::tpd::TNodeId;
use tasty::{ANY, NOTHING, NameId, SymbolId, TypeId, TypeVars, Universe};

impl Typer<'_> {
    /// The type of polymorphic `f` applied to `args`, which must be within the bounds of its
    /// type parameters, or constrained to be if they are type variables; the `Object` bound of a
    /// Java member's type parameter admits any type (dotty's `FromJavaObject`).
    pub fn instantiated(&mut self, f: TNodeId, args: &[TypeId]) -> Result<TypeId, Refusal> {
        self.instantiated_with(f, args, false)
    }

    /// `instantiated`, without the kind check of those of `args` that are fresh type variables.
    pub fn instantiated_with(&mut self, f: TNodeId, args: &[TypeId], fresh: bool) -> Result<TypeId, Refusal> {
        self.instantiation(f, args, fresh, None)
    }

    /// `instantiated_with`, collecting the arguments outside their bounds into `outside` if
    /// given instead of refusing.
    pub fn instantiation(
        &mut self,
        f: TNodeId,
        args: &[TypeId],
        fresh: bool,
        mut outside: Option<&mut Vec<Violation>>,
    ) -> Result<TypeId, Refusal> {
        let fun_tpe = self.tpd.tpe(f);
        let info = self.method_info(fun_tpe).unwrap_or(fun_tpe);
        let Some(poly) = self.u.poly(info) else {
            return Err(Refusal::gap("type application of a non-polymorphic method"));
        };
        let (binder, result, params) = (poly.binder, poly.result, poly.params.to_vec());
        if args.len() != params.len() {
            return Err(Refusal::gap("wrong number of type arguments"));
        }
        let names: Vec<NameId> = params.iter().map(|&(n, _)| n).collect();
        let method = self.tpd.sym(self.tpd.meth_part(f));
        let of_java = method.is_some_and(|m| self.is_java_member(m));
        let class_params = self.java_class_params(method.filter(|_| of_java));
        let tparams = method.and_then(|m| self.clause_type_params(m, &names)).filter(|_| fresh);
        for (i, (&(_, bounds), &arg)) in params.iter().zip(args).enumerate() {
            let bounds = self.instantiate_poly(bounds, binder, &names, args, method);
            let (lo, hi, arity) = self.bounds_of(bounds);
            let unbounded = class_params.get(i).is_some_and(|&p| self.is_unbounded(p));
            let lo = lo.filter(|_| !unbounded);
            let java_object = unbounded || of_java && self.u.class_symbol(hi) == Some(self.u.defn().object);
            let object_bounded = java_object || of_java && self.is_exactly_any(hi);
            let hi = if java_object { ANY } else { hi };
            let var = self.u.var(arg).filter(|_| fresh);
            if let Some(v) = var {
                self.constraint.declare(self.u, arg, lo.unwrap_or(NOTHING), hi);
                self.constraint.declare_upper_vars(self.u, v, hi, args);
                if let Some(tparams) = &tparams {
                    self.constraint.set_origin(self.u, arg, tparams[i]);
                }
                if object_bounded {
                    self.constraint.declare_java_object_bounded(self.u, arg);
                }
            }
            let any_kind = self.u.class_symbol(hi) == Some(self.u.defn().any_kind);
            if var.is_none() && !any_kind && !self.is_nothing_arg(arg) {
                let found = self.type_arity(arg);
                let seen = self.u.dealias(arg);
                let of_any_kind = self.u.class_symbol(seen) == Some(self.u.defn().any_kind);
                let wrong = if seen == arg { found } else { self.type_arity(seen) } != arity;
                match outside.as_deref_mut() {
                    Some(outside) if wrong || of_any_kind => {
                        let upper = (arity > 0).then_some(hi);
                        outside.push(Violation { index: i, upper, lower: None, wrong_kind: true });
                        continue;
                    }
                    None if wrong => return Err(Refusal::gap("type argument of another kind")),
                    _ => {}
                }
            }
            let within = |t: &mut Self, a: TypeId, b: TypeId| {
                let outer = t.u.set_checks_bounds_or_self_type(var.is_none());
                let conforms = t.conforms(a, b);
                t.u.set_checks_bounds_or_self_type(outer);
                conforms
            };
            let upper = match var {
                _ if java_object => true,
                Some(v)
                    if (self.u.dealias(hi) != hi
                        || hi != ANY && self.u.class_symbol(hi) == Some(self.u.defn().any))
                        && self.open_vars(hi).is_empty() =>
                {
                    self.constraint.add_upper(self.u, v, hi)
                }
                _ => within(self, arg, hi),
            };
            let pure_free = if outside.is_some() { self.without_pure(hi) } else { Some(hi) };
            let upper = upper || pure_free.is_none_or(|h| h != hi && within(self, arg, h));
            let lower = |t: &mut Self, lo: TypeId| match (var, t.u.var(lo)) {
                (Some(v), Some(w)) if !args.contains(&lo) && t.constraint.is_pending(w) => {
                    t.constraint.add_declared_lower_var(t.u, v, w)
                }
                (Some(v), _) if t.u.dealias(lo) != lo && t.open_vars(lo).is_empty() => {
                    t.constraint.add_lower(t.u, v, lo)
                }
                (Some(v), _) if t.is_unchecked_lower(lo, hi) => {
                    t.constraint.add_declared_lower(v, lo);
                    true
                }
                (Some(v), _) if t.open_vars(lo).is_empty() && !t.open_vars(hi).is_empty() => {
                    if !within(t, lo, arg) {
                        t.constraint.add_declared_lower(v, lo);
                    }
                    true
                }
                (v, _) => {
                    let conforms = within(t, lo, arg);
                    if let Some(v) = v {
                        t.constraint.keep_declared_union(t.u, v, lo);
                    }
                    conforms
                }
            };
            let below = (upper || outside.is_some()) && lo.is_some_and(|lo| !lower(self, lo));
            if !upper || below {
                let Some(outside) = outside.as_deref_mut() else {
                    return Err(self.outside_bounds(info, args));
                };
                outside.push(Violation {
                    index: i,
                    upper: (!upper).then(|| pure_free.unwrap_or(hi)),
                    lower: lo.filter(|_| below),
                    wrong_kind: false,
                });
            }
        }
        let instantiated = self.instantiate_poly(result, binder, &names, args, method);
        let instantiated = self.with_false_deps_dealiased(instantiated, method);
        Ok(if fresh { instantiated } else { self.with_case_fields(instantiated) })
    }

    /// Checks whether declared bounds `lo` and `hi` of a type parameter have no type variables and
    /// comparing `lo` with a variable would lose it: it is not known to conform to `hi`, or it is
    /// another type below `Nothing`.
    fn is_unchecked_lower(&mut self, lo: TypeId, hi: TypeId) -> bool {
        if self.u.is_nothing(lo) || !self.open_vars(lo).is_empty() || !self.open_vars(hi).is_empty() {
            return false;
        }
        let body = self.u.lambda(lo).map_or(lo, |l| l.result);
        let below_nothing = !self.u.is_nothing_bound(body) && self.conforms(body, NOTHING);
        below_nothing || !self.conforms(lo, hi)
    }

    /// Determines the type parameters of method `m` that a clause of type parameters `names`
    /// declares: all of them, else those of an extension (`extension [T](p: P[T])`) or of the
    /// method after it, as `[A, Elems]` of `fromProductTyped`.
    fn clause_type_params(&self, m: SymbolId, names: &[NameId]) -> Option<Vec<SymbolId>> {
        let all = self.u.type_params(m);
        if all.len() == names.len() {
            return Some(all);
        }
        let n = names.len().min(all.len());
        let named = |u: &Universe, ps: &[SymbolId]| {
            ps.len() == names.len() && ps.iter().zip(names).all(|(&p, &n)| u.symbol(p).name == u.name(n))
        };
        let (first, last) = (&all[..n], &all[all.len() - n..]);
        [first, last].into_iter().find(|ps| named(self.u, ps)).map(<[SymbolId]>::to_vec)
    }
}
