// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//! The applications `quotes.reflect` builds.

use super::Reflect;
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::Refusal;
use crate::typer::effective_constructors::effective_constructor_info;
use crate::typer::type_apply::instantiate_poly;
use tasty::tags::CLASSconst;
use tasty::{Binding, NameId, Type, TypeId};

/// The refusal of `Apply` of a polymorphic term to value arguments, an error dotty reports
/// (`TypeAssigner`'s `takesNoParamsMsg`).
const POLY_APPLIED: Refusal = Refusal::dotty_error("Apply of a polymorphic term to value arguments");

/// The refusal of `TypeApply` of a term whose type takes no such type arguments.
const NO_POLY: Refusal = Refusal::gap("TypeApply of a term that takes no such type arguments");

impl Reflect<'_> {
    /// `Apply(fun, args)` (dotty's `tpd.Apply`), of the result of `fun`'s method type for the
    /// arguments' types.
    pub fn apply(&mut self, fun: TNodeId, args: &[TNodeId]) -> Result<TNodeId, Refusal> {
        let span = self.span;
        let tpe = self.apply_type(fun, args)?;
        Ok(self.build()?.apply(fun, args, tpe, span))
    }

    /// Determines the type of `Apply(fun, args)`: the result of `fun`'s method type for the
    /// arguments' types.
    pub fn apply_type(&mut self, fun: TNodeId, args: &[TNodeId]) -> Result<TypeId, Refusal> {
        let info = self.applied_info(fun);
        let Some(Binding { binder, params, result, .. }) = self.u.method(info) else {
            return Err(match self.u.ty(info) {
                Type::Poly { .. } => POLY_APPLIED,
                _ => Refusal::gap("Apply of a term that takes no arguments"),
            });
        };
        if params.len() != args.len() {
            return Err(Refusal::gap("Apply with another number of arguments than parameters"));
        }
        let names: Vec<NameId> = params.iter().map(|&(n, _)| n).collect();
        let tpes: Vec<TypeId> = args.iter().map(|&a| self.tpd.tpe(a)).collect();
        let meth = self.tpd.sym(self.tpd.meth_part(fun));
        Ok(crate::typer::dependent_params::applied_result(self.u, result, (binder, &names), meth, &tpes))
    }

    /// Determines the method or polymorphic type of `fun`, of a constructor with the type it
    /// constructs as its result: `new Array` is of type `[T](length: Int): Array[T]`.
    fn applied_info(&mut self, fun: TNodeId) -> TypeId {
        let tpe = self.tpd.tpe(fun);
        let info = self.u.widen(tpe);
        match self.u.sym_ref(tpe) {
            Some((prefix, s)) => effective_constructor_info(self.u, s, info, prefix),
            None => info,
        }
    }

    /// `Term.appliedToTypes(args)`, `fun` itself for no arguments (dotty's `appliedToTypeTrees`).
    pub fn applied_to_types(&mut self, fun: TNodeId, args: &[TypeId]) -> Result<TNodeId, Refusal> {
        if args.is_empty() {
            return Ok(fun);
        }
        let span = self.span;
        if let (Some(f), &[arg]) = (self.tpd.sym(fun), args)
            && self.u.full_name(f) == crate::defn::CLASS_OF
        {
            let tpe = self.u.intern_type(Type::Constant(CLASSconst, i64::from(arg.0)));
            return Ok(self.tpd.node(T::ClassLiteral { tpe: arg }, span, Some(tpe), None));
        }
        let tpts: Vec<TNodeId> = args
            .iter()
            .map(|&a| self.tpd.node(T::TypeTree { inferred: false }, span, Some(a), None))
            .collect();
        let refused = Refusal::gap("appliedToTypes of a term that takes no such type arguments");
        self.type_apply(fun, &tpts).map_err(|_| refused)
    }

    /// `TypeApply(fun, tpts)`, of `fun`'s polymorphic type instantiated with the trees' types.
    pub fn type_apply(&mut self, fun: TNodeId, tpts: &[TNodeId]) -> Result<TNodeId, Refusal> {
        let tpe = self.type_apply_type(fun, tpts)?;
        let span = self.span;
        Ok(self.build()?.type_apply(fun, tpts, tpe, span))
    }

    /// Determines the type of `TypeApply(fun, tpts)`: `fun`'s polymorphic type instantiated with
    /// the trees' types.
    pub fn type_apply_type(&mut self, fun: TNodeId, tpts: &[TNodeId]) -> Result<TypeId, Refusal> {
        let info = self.applied_info(fun);
        let Some(Binding { binder, params, result, .. }) = self.u.poly(info) else {
            return Err(NO_POLY);
        };
        if params.len() != tpts.len() {
            return Err(NO_POLY);
        }
        let names: Vec<NameId> = params.iter().map(|&(n, _)| n).collect();
        let args: Vec<TypeId> = tpts.iter().map(|&t| self.tpd.tpe(t)).collect();
        Ok(instantiate_poly(self.u, result, (binder, &names), &args, self.tpd.sym(fun)))
    }
}
