// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Closures: lambdas of `FunctionN` and `FunctionXXL` whose bodies are inlined into typed closures,
//! and of JS function types, arrow functions (dotty's `genClosure`).

use super::delambdafy::{THIS, var_def};
use super::refs::Qualifier;
use super::{Gen, ir, unsupported};
use lower::{Known, Result};
use sjsir::{
    ArrayTypeRef, BaseTypeRef, ClassName, Closure, ClosureFlags, LocalIdent, LocalName, MethodName,
    NewLambdaDescriptor, ParamDef, Position, SimpleMethodName, Tree, TreeKind, Type, TypeRef,
};
use tasty::tags::STATIC;
use tasty::{Erased, SymbolId};
use typer::tpd::{TNodeId, Tree as T};

/// The base class of lambdas of `FunctionN` (`scala.runtime.AbstractFunctionN`).
const ABSTRACT_FUNCTION: &str = "scala.runtime.AbstractFunction";
/// The prefix of the function classes `scala.FunctionN`.
const FUNCTION: &str = "scala.Function";

/// What a lambda implements.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LambdaKind {
    /// `scala.FunctionN`.
    Function,
    Xxl,
    /// A JS function type, an arrow function.
    Js,
}

impl Gen<'_, '_> {
    /// Generates closure `t` as a lambda of its function class (dotty's `genClosure`): a typed
    /// closure capturing the receiver and environment of its body; refuses other SAM classes.
    pub fn gen_closure(&mut self, t: TNodeId) -> Result<Tree> {
        let pos = self.pos_of(t);
        let T::Closure { env, meth, tpt } = *self.l.tpd.tree(t) else { unreachable!("a closure") };
        let target = self.l.tpd.sym(meth).expect("a closure's method");
        let env = self.l.tpd.items(env).to_vec();
        let kind = self.lambda_kind(t, tpt)?;
        let xxl = kind == LambdaKind::Xxl;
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
        let closure = self.gen_typed_closure(t, (target, static_, env.len()), captures, (xxl, &pos));
        self.locals = outer;
        let mut closure = closure?;
        if kind == LambdaKind::Js {
            closure.flags = ClosureFlags::ARROW;
            return Ok(Tree::new(TreeKind::Closure(Box::new(closure)), pos));
        }
        let arity = closure.params.len();
        let fun = Tree::new(TreeKind::Closure(Box::new(closure)), pos.clone());
        let object = || ir(ClassName::new(sjsir::OBJECT_CLASS));
        let apply = ir(SimpleMethodName::new(names::nme::APPLY))?;
        let (descriptor, name) = match xxl {
            true => {
                let descriptor = NewLambdaDescriptor {
                    super_class: object()?,
                    interfaces: vec![ir(ClassName::new(tasty::defn::FUNCTION_XXL))?],
                    method_name: ir(MethodName::new(
                        apply,
                        vec![object_array()?],
                        TypeRef::Class(object()?),
                    ))?,
                    param_types: vec![object_array_type()?],
                    result_type: Type::Any,
                };
                (descriptor, ir(ClassName::new(tasty::defn::FUNCTION_XXL))?)
            }
            false => {
                let refs = vec![TypeRef::Class(object()?); arity];
                let descriptor = NewLambdaDescriptor {
                    super_class: ir(ClassName::new(format!("{ABSTRACT_FUNCTION}{arity}")))?,
                    interfaces: Vec::new(),
                    method_name: ir(MethodName::new(apply, refs, TypeRef::Class(object()?)))?,
                    param_types: vec![Type::Any; arity],
                    result_type: Type::Any,
                };
                (descriptor, ir(ClassName::new(format!("{FUNCTION}{arity}")))?)
            }
        };
        let tpe = Type::Class { name, nullable: false, exact: false };
        Ok(Tree::new(TreeKind::NewLambda { descriptor: Box::new(descriptor), fun: Box::new(fun), tpe }, pos))
    }

    /// Generates the typed closure of lambda body `target` capturing `captures`, its receiver
    /// first unless `static_`, then `env` values; its parameters are arrays for `FunctionXXL`.
    fn gen_typed_closure(
        &mut self,
        t: TNodeId,
        (target, static_, env): (SymbolId, bool, usize),
        capture_values: Vec<Tree>,
        (xxl, pos): (bool, &Position),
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
                ptpe: if xxl { object_array_type()? } else { Type::Any },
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

    /// Classifies closure `t` of type tree `tpt` by the class it implements; a closure without
    /// type tree implements the `FunctionN` of its arity. Refuses other Scala classes, a
    /// `js.ThisFunction` and a JS function type whose method has a repeated parameter.
    fn lambda_kind(&mut self, t: TNodeId, tpt: Option<TNodeId>) -> Result<LambdaKind> {
        let Some(tpt) = tpt else { return Ok(LambdaKind::Function) };
        let tpe = self.l.tpd.tpe(tpt);
        let class = self.l.u.class_symbol(tpe);
        let at = self.l.tpd.span(t);
        if let Some(c) = class.filter(|&c| self.is_js_type(c)) {
            if self.l.u.linearization(c).iter().any(|&b| self.l.is_known(b, Known::JsThisFunction)) {
                return unsupported(at, "a lambda of a js.ThisFunction on Scala.js");
            }
            let sam = lower::abstract_methods(self.l, c);
            if sam.into_iter().any(|m| self.repeated_params(m).contains(&true)) {
                return unsupported(at, "a JS function lambda with a repeated parameter on Scala.js");
            }
            return Ok(LambdaKind::Js);
        }
        match class.map(|c| self.l.u.full_name(c)).as_deref() {
            Some(tasty::defn::FUNCTION_XXL) => Ok(LambdaKind::Xxl),
            Some(c) if c.strip_prefix(FUNCTION).is_some_and(|n| n.parse::<usize>().is_ok()) => {
                Ok(LambdaKind::Function)
            }
            _ => unsupported(at, "a lambda of a class other than FunctionN on Scala.js"),
        }
    }

    /// Unboxes `value` to erased type `tpe` (dotty's `unbox`).
    fn unboxed(&mut self, value: Tree, tpe: &Erased, pos: &Position) -> Result<Tree> {
        Ok(match (tpe, self.ir_type(tpe)?) {
            (Erased::Prim(_), t) => {
                Tree::new(TreeKind::AsInstanceOf { expr: Box::new(value), tpe: t }, pos.clone())
            }
            (Erased::Unit, _) => value,
            (_, t) => self.as_instance_of(value, &t, pos.clone())?,
        })
    }
}

/// Refers to type `Object[]`.
fn object_array() -> Result<TypeRef> {
    let base = BaseTypeRef::Class(ir(ClassName::new(sjsir::OBJECT_CLASS))?);
    Ok(TypeRef::Array(ArrayTypeRef { base, dimensions: 1 }))
}

/// Converts type `Object[]` to a nullable IR type.
fn object_array_type() -> Result<Type> {
    let TypeRef::Array(type_ref) = object_array()? else { unreachable!("an array") };
    Ok(Type::Array { type_ref, nullable: true, exact: false })
}

/// Boxes `body` of erased type `tpe`: a unit body followed by `undefined` (dotty's `box`).
fn boxed(body: Tree, tpe: &Erased, pos: &Position) -> Tree {
    match tpe {
        Erased::Unit => Tree::block(vec![body, Tree::new(TreeKind::Undefined, pos.clone())], pos.clone()),
        _ => body,
    }
}
