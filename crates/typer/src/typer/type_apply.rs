// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Type applications: explicit `f[T]` (dotty's `typedTypeApply`), the arguments outside their
//! bounds recorded for the check after typing, and instantiation, bounds checked or added to the
//! constraint.

use super::protos::PolyProto;
use super::type_arg_bounds::Violation;
use super::{Pt, Refusal, Typer};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{List, NodeId};
use tasty::{ANY, Binder, NameId, SymbolId, Type, TypeId, TypeVars};

/// The context of the type arguments of method `fun_name` applied in `ctx`.
fn type_arg_ctx(fun_name: Option<&str>, ctx: Ctx) -> Ctx {
    match fun_name.and_then(|n| n.strip_prefix("scala.compiletime.package$package$.")) {
        Some("constValue" | "constValueOpt") => ctx.with_mode(ctx.mode.with(Mode::CONST_VALUE_ARG)),
        _ => ctx,
    }
}

impl Typer<'_> {
    pub fn typed_type_apply(&mut self, id: NodeId, fun: NodeId, args: List, pt: Pt, ctx: Ctx) -> TNodeId {
        let poly = self.poly_protos.len();
        let arg_ids = self.ast.items(args).to_vec();
        if let Some(named) = self.named_type_apply(id, fun, &arg_ids, pt, ctx) {
            return named;
        }
        self.poly_protos.push(PolyProto { args: arg_ids.clone(), ctx, pt, typed: None });
        let f = self.typed(fun, Pt::PolyFun(poly), ctx);
        let fun_name = self.tpd.sym(f).map(|s| self.u.full_name(s));
        let class_of = fun_name.as_deref() == Some("scala.Predef$.classOf");
        let f = match self.with_apply(f, Pt::PolyFun(poly), ctx) {
            Ok(f) => f,
            Err(what) => return self.unsupported(id, what),
        };
        if self.is_pending_dynamic(f) {
            return self.dynamic_type_apply(f, arg_ids, pt, ctx);
        }
        if self.is_error(f) {
            let typed = self.poly_protos[poly].typed.take();
            return self.type_apply_of_error(id, &arg_ids, typed, ctx);
        }
        let arg_ctx = type_arg_ctx(fun_name.as_deref(), ctx);
        let typed_args: Vec<TNodeId> = match self.poly_protos[poly].typed.take() {
            Some(typed) => typed,
            None => arg_ids.iter().map(|&a| self.typed_type(a, arg_ctx)).collect(),
        };
        let arg_types = match typed_args.iter().map(|&a| self.adapted_type_arg(a)).collect() {
            Ok::<Vec<TypeId>, _>(types) => types,
            Err(what) => return self.unsupported(id, what),
        };
        if let Some(error) = self.wrong_type_args_of_method(id, f, &arg_ids) {
            return error;
        }
        let mut outside = Vec::new();
        let mut tpe = match self.instantiation(f, &arg_types, false, Some(&mut outside)) {
            Ok(tpe) => tpe,
            Err(what) => return self.unsupported(id, what),
        };
        let spans: Vec<_> = typed_args.iter().map(|&a| self.tpd.span(a)).collect();
        if self.wrong_kinds(&arg_types, &spans, &outside) {
            if !self.u.method(tpe).is_some_and(|m| m.implicit) {
                return self.error_tree(self.ast.span(id));
            }
            outside.clear();
        }
        if class_of {
            tpe = match self.class_of_constant(&arg_types) {
                Ok(constant) => constant,
                Err(what) => return self.unsupported(id, what),
            };
        }
        let args = self.tpd.list(&typed_args);
        let applied = self.tpd.node(T::TypeApply { fun: f, args }, self.ast.span(id), Some(tpe), None);
        if !outside.is_empty() {
            self.record_out_of_bounds(applied, &arg_types, &spans, outside);
        }
        self.with_type_quote_tags(applied, fun_name.as_deref(), ctx)
    }

    /// Gives the constant type of `classOf[T]` for its type arguments `args`.
    fn class_of_constant(&mut self, args: &[TypeId]) -> Result<TypeId, Refusal> {
        let &[arg] = args else { return Err(Refusal::gap("classOf")) };
        let module = self.u.sym_of(arg).is_some_and(|s| self.u.symbol(s).flags.has(tasty::tags::OBJECT));
        if !module && !self.is_class_type(arg, true) {
            return Err(Refusal::gap("classOf of a type that is not a class"));
        }
        Ok(self.u.intern_type(Type::Constant(tasty::tags::CLASSconst, i64::from(arg.0))))
    }

    /// Types the arguments `args` of type application `id`, unless `typed` while typing its
    /// erroneous function, and returns an error tree.
    fn type_apply_of_error(
        &mut self,
        id: NodeId,
        args: &[NodeId],
        typed: Option<Vec<TNodeId>>,
        ctx: Ctx,
    ) -> TNodeId {
        if typed.is_none() {
            for &a in args {
                self.typed_type(a, ctx);
            }
        }
        self.error_tree(self.ast.span(id))
    }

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
        for (i, (&(_, bounds), &arg)) in params.iter().zip(args).enumerate() {
            let bounds = self.instantiate_poly(bounds, binder, &names, args, method);
            let (lo, hi, arity) = self.bounds_of(bounds);
            let unbounded = class_params.get(i).is_some_and(|&p| self.is_unbounded(p));
            let lo = lo.filter(|_| !unbounded);
            let java_object = unbounded || of_java && self.u.class_symbol(hi) == Some(self.u.defn().object);
            let object_bounded = java_object || of_java && self.is_exactly_any(hi);
            let hi = if java_object { ANY } else { hi };
            let var = self.u.var(arg).filter(|_| fresh);
            if var.is_some() {
                self.constraint.declare(self.u, arg, lo.unwrap_or(tasty::NOTHING), hi);
                if object_bounded {
                    self.constraint.declare_java_object_bounded(self.u, arg);
                }
            }
            let any_kind = self.u.class_symbol(hi) == Some(self.u.defn().any_kind);
            if var.is_none() && !any_kind && !self.is_nothing_arg(arg) {
                let of_any_kind = self.u.class_symbol(arg) == Some(self.u.defn().any_kind);
                let wrong = self.type_arity(arg) != arity;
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
                _ => within(t, lo, arg),
            };
            let below = (upper || outside.is_some()) && lo.is_some_and(|lo| !lower(self, lo));
            if !upper || below {
                let Some(outside) = outside.as_deref_mut() else {
                    return Err(super::implicits::OUTSIDE_BOUNDS);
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

    /// `t` with the type parameters of binder `binder`, named `names`, and the type parameter
    /// symbols of `method`, or of the original of a copy `method`, replaced by `args`.
    pub fn instantiate_poly(
        &mut self,
        t: TypeId,
        binder: Binder,
        names: &[NameId],
        args: &[TypeId],
        method: Option<SymbolId>,
    ) -> TypeId {
        let method = method.map(|m| self.mapped_alts.get(&m).map_or(m, |&(o, _)| o));
        instantiate_poly(self.u, t, (binder, names), args, method)
    }
}

/// `t` with the type parameters of binder `binder`, named `names`, and the type parameter
/// symbols of `method` replaced by `args`, the false dependencies of its method results dealiased.
pub fn instantiate_poly(
    u: &mut tasty::Universe,
    t: TypeId,
    (binder, names): (Binder, &[NameId]),
    args: &[TypeId],
    method: Option<SymbolId>,
) -> TypeId {
    let params: Vec<TypeId> =
        (0..names.len()).map(|i| u.intern_type(Type::Param(binder, i as u32))).collect();
    let t = u.map_type(t, &mut |u, part| match *u.ty(part) {
        Type::Sym(_, s) if method.is_some() && u.symbol(s).owner == method && u.is_type_symbol(s) => {
            let name = &u.symbol(s).name;
            names.iter().position(|&n| u.name(n) == name).map(|i| params[i])
        }
        _ => None,
    });
    let t = u.subst(t, binder, names, args);
    super::implicits::method_without_false_deps(u, t, method)
}
