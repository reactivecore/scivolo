// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Type applications: explicit `f[T]` (dotty's `typedTypeApply`), the arguments outside their
//! bounds recorded for the check after typing, and the substitution of type parameters.

use super::protos::PolyProto;
use super::{Pt, Refusal, Typer};
use crate::ctx::{Ctx, Mode};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{List, NodeId};
use tasty::{Binder, NameId, SymbolId, Type, TypeId};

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
        let instantiated =
            self.without_body_relations(|t| t.instantiation(f, &arg_types, false, Some(&mut outside)));
        let mut tpe = match instantiated {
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
