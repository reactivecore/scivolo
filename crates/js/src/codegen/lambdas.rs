// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Closures: lambdas of `FunctionN` whose bodies are inlined into typed closures (dotty's
//! `genClosure`).

use super::delambdafy::{THIS, var_def};
use super::encode::ir_type;
use super::refs::Qualifier;
use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{
    ClassName, Closure, ClosureFlags, LocalIdent, LocalName, MethodName, NewLambdaDescriptor, ParamDef,
    Position, SimpleMethodName, Tree, TreeKind, Type, TypeRef,
};
use tasty::tags::STATIC;
use tasty::{Erased, SymbolId};
use typer::tpd::{TNodeId, Tree as T};

/// The base class of lambdas of `FunctionN` (`scala.runtime.AbstractFunctionN`).
const ABSTRACT_FUNCTION: &str = "scala.runtime.AbstractFunction";
/// The prefix of the function classes `scala.FunctionN`.
const FUNCTION: &str = "scala.Function";

impl Gen<'_, '_> {
    /// Generates closure `t` as a lambda of its function class (dotty's `genClosure`): a typed
    /// closure capturing the receiver and environment of its body; refuses other SAM classes.
    pub fn gen_closure(&mut self, t: TNodeId) -> Result<Tree> {
        let pos = self.pos_of(t);
        let T::Closure { env, meth, tpt } = *self.l.tpd.tree(t) else { unreachable!("a closure") };
        let target = self.l.tpd.sym(meth).expect("a closure's method");
        let arity = self.function_arity(t, tpt)?;
        let env = self.l.tpd.items(env).to_vec();
        let static_ = self.l.u.symbol(target).flags.has(STATIC);
        let mut captures = Vec::new();
        if !static_ {
            let receiver = match self.receiver_of(meth, t)? {
                Qualifier::This(c) if Some(c) == self.class => {
                    let start = syntax::ast::Span::at(self.l.tpd.span(t).start());
                    let at = self.pos(start);
                    self.gen_this(at)
                }
                q => self.gen_qualifier(q)?,
            };
            captures.push(receiver);
        }
        for &e in &env {
            captures.push(self.gen_expr(e)?);
        }
        let outer = std::mem::take(&mut self.locals);
        let closure = self.gen_typed_closure(t, (target, static_, env.len()), captures, &pos);
        self.locals = outer;
        let fun = Tree::new(TreeKind::Closure(Box::new(closure?)), pos.clone());
        let object = TypeRef::Class(ir(ClassName::new(sjsir::OBJECT_CLASS))?);
        let method_name = MethodName::new(
            ir(SimpleMethodName::new(names::nme::APPLY))?,
            vec![object.clone(); arity],
            object,
        );
        let descriptor = NewLambdaDescriptor {
            super_class: ir(ClassName::new(format!("{ABSTRACT_FUNCTION}{arity}")))?,
            interfaces: Vec::new(),
            method_name: ir(method_name)?,
            param_types: vec![Type::Any; arity],
            result_type: Type::Any,
        };
        let name = ir(ClassName::new(format!("{FUNCTION}{arity}")))?;
        let tpe = Type::Class { name, nullable: false, exact: false };
        Ok(Tree::new(TreeKind::NewLambda { descriptor: Box::new(descriptor), fun: Box::new(fun), tpe }, pos))
    }

    /// Generates the typed closure of lambda body `target` capturing `captures`, its receiver
    /// first unless `static_`, then `env` values.
    fn gen_typed_closure(
        &mut self,
        t: TNodeId,
        (target, static_, env): (SymbolId, bool, usize),
        capture_values: Vec<Tree>,
        pos: &Position,
    ) -> Result<Closure> {
        let this_local = (!static_).then(|| self.locals.fresh(Some(THIS)));
        let def = self.gen_delambdafy_target(target, this_local.clone(), t)?;
        let mut params = self.with_receiver(def.args, this_local, target, pos)?;
        let method_params = params.split_off(env + usize::from(!static_));
        let names = self.param_names(target).split_off(env);
        let types = self.l.u.erased_method(target).0.split_off(env);
        let mut formal = Vec::new();
        let mut stats = Vec::new();
        for ((name, tpe), param) in names.iter().zip(&types).zip(method_params) {
            let local = ir(LocalName::new(self.locals.fresh(Some(&tasty::encode(name)))))?;
            let ident = LocalIdent { name: local, pos: pos.clone() };
            let p = ParamDef {
                name: ident,
                original_name: Some(name.as_str().into()),
                ptpe: Type::Any,
                mutable: false,
                pos: pos.clone(),
            };
            let value = self.unboxed(super::forwarders::param_ref(&p), tpe, pos)?;
            formal.push(p);
            stats.push(var_def(param, value, pos));
        }
        let result = self.l.u.erased_method(target).1;
        stats.push(boxed(def.body.expect("a lambda's body"), &result, pos));
        Ok(Closure {
            flags: ClosureFlags::TYPED,
            capture_params: params,
            params: formal,
            rest_param: None,
            result_type: Type::Any,
            body: Tree::block(stats, pos.clone()),
            capture_values,
        })
    }

    /// Determines the arity of the function class closure `t` of type tree `tpt` implements;
    /// refuses other classes.
    fn function_arity(&mut self, t: TNodeId, tpt: Option<TNodeId>) -> Result<usize> {
        let tpe = tpt.map_or_else(|| self.l.tpd.tpe(t), |tpt| self.l.tpd.tpe(tpt));
        let class = self.l.u.class_symbol(tpe).map(|c| self.l.u.full_name(c));
        let arity = class.as_deref().and_then(|c| c.strip_prefix(FUNCTION)).and_then(|n| n.parse().ok());
        match arity {
            Some(n) => Ok(n),
            None => unsupported(self.l.tpd.span(t), "a lambda of a class other than FunctionN on Scala.js"),
        }
    }

    /// Unboxes `value` to erased type `tpe` (dotty's `unbox`).
    fn unboxed(&mut self, value: Tree, tpe: &Erased, pos: &Position) -> Result<Tree> {
        Ok(match (tpe, ir_type(tpe)?) {
            (Erased::Prim(_), t) => {
                Tree::new(TreeKind::AsInstanceOf { expr: Box::new(value), tpe: t }, pos.clone())
            }
            (Erased::Unit, _) => value,
            (_, t) => self.as_instance_of(value, &t, pos.clone())?,
        })
    }
}

/// Boxes `body` of erased type `tpe`: a unit body followed by `undefined` (dotty's `box`).
fn boxed(body: Tree, tpe: &Erased, pos: &Position) -> Tree {
    match tpe {
        Erased::Unit => Tree::block(vec![body, Tree::new(TreeKind::Undefined, pos.clone())], pos.clone()),
        _ => body,
    }
}
