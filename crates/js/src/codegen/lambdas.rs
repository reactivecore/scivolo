// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Closures: lambdas of `FunctionN` and `FunctionXXL` whose bodies are inlined into typed closures,
//! and of JS function types, arrow functions (dotty's `genClosure`).

use super::boxes::boxed;
use super::delambdafy::{THIS, var_def};
use super::lambda_kinds::LambdaKind;
use super::refs::Qualifier;
use super::{Gen, ir};
use lower::Result;
use sjsir::{
    ArrayTypeRef, BaseTypeRef, ClassName, Closure, ClosureFlags, LocalIdent, LocalName, MethodName,
    NewLambdaDescriptor, ParamDef, Position, SimpleMethodName, Tree, TreeKind, Type, TypeRef,
};
use tasty::SymbolId;
use tasty::tags::STATIC;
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
        let env = self.l.tpd.items(env).to_vec();
        let kind = self.lambda_kind(t, tpt)?;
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
        let closure = self.gen_typed_closure(t, (target, static_, env.len()), captures, (kind, &pos));
        self.locals = outer;
        let mut closure = closure?;
        let this_function = matches!(kind, LambdaKind::ThisFunction { .. });
        if this_function && !closure.params.is_empty() {
            let closure = this_function_of(closure, &pos);
            return Ok(Tree::new(TreeKind::Closure(Box::new(closure)), pos));
        }
        if this_function {
            let message =
                "The SAM or apply method for a js.ThisFunction must have a leading non-varargs parameter";
            self.l.report_error(self.l.tpd.span(t), message);
        }
        if matches!(kind, LambdaKind::Js { .. } | LambdaKind::ThisFunction { .. }) {
            closure.flags = ClosureFlags::ARROW;
            return Ok(Tree::new(TreeKind::Closure(Box::new(closure)), pos));
        }
        let arity = closure.params.len();
        let fun = Tree::new(TreeKind::Closure(Box::new(closure)), pos.clone());
        let object = || ir(ClassName::new(sjsir::OBJECT_CLASS));
        let apply = ir(SimpleMethodName::new(names::nme::APPLY))?;
        let (descriptor, name) = match kind == LambdaKind::Xxl {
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
    /// first unless `static_`, then `env` values; its parameters are arrays for `FunctionXXL`, its
    /// last parameter the rest parameter of a JS function with a repeated one.
    fn gen_typed_closure(
        &mut self,
        t: TNodeId,
        (target, static_, env): (SymbolId, bool, usize),
        capture_values: Vec<Tree>,
        (kind, pos): (LambdaKind, &Position),
    ) -> Result<Closure> {
        let xxl = kind == LambdaKind::Xxl;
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
            let value = match kind.repeated() && formal.len() + 1 == types.len() {
                true => self.gen_js_array_to_var_args(super::forwarders::param_ref(&p), pos)?,
                false => self.unboxed(super::forwarders::param_ref(&p), tpe, pos)?,
            };
            formal.push(p);
            stats.push(var_def(param, value, pos));
        }
        let rest_param = match kind.repeated() {
            true => formal.pop(),
            false => None,
        };
        let result = self.l.u.erased_method(target).1;
        stats.push(boxed(def.body.expect("a lambda's body"), &result, pos));
        Ok(Closure {
            flags: ClosureFlags::TYPED,
            capture_params: params,
            params: formal,
            rest_param,
            result_type: Type::Any,
            body: Tree::block(stats, pos.clone()),
            capture_values,
        })
    }
}

/// Turns typed `closure` of a `js.ThisFunction` at `pos` into a JS function whose `this` its first
/// parameter stands for.
fn this_function_of(mut closure: Closure, pos: &Position) -> Closure {
    let this_param = closure.params.remove(0);
    let at = this_param.pos.clone();
    let this =
        Tree::new(TreeKind::VarRef { name: LocalName::this(), tpe: this_param.ptpe.clone() }, at.clone());
    let this_def = var_def(this_param, this, &at);
    let body = std::mem::replace(&mut closure.body, Tree::new(TreeKind::Skip, pos.clone()));
    closure.body = Tree::block(vec![this_def, body], pos.clone());
    closure.flags = ClosureFlags::FUNCTION;
    closure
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
