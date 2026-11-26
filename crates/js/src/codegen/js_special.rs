// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The control-flow primitives of `js.special` and `js.async`/`js.await` (dotty's
//! `genJSPrimitive` for `FORIN`, `JS_TRY_CATCH`, `JS_ASYNC` and `JS_AWAIT`).

use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{ClosureFlags, LocalIdent, LocalName, Position, Tree, TreeKind, TreeOrJsSpread, Type};
use typer::tpd::{TNodeId, Tree as T};

/// The class of the import that allows `js.await` outside `js.async` on WebAssembly.
const ALLOW_ORPHAN_AWAIT: &str = "scala.scalajs.js.wasm.JSPI.allowOrphanJSAwait$";
/// dotty's error on `` js.`new`.target `` outside a JS class constructor.
const ILLEGAL_NEW_TARGET: &str = "Illegal use of js.`new`.target.\n\
    It can only be used in the constructor of a JS class, \
    as a statement or in the rhs of a val or var.\n\
    It cannot be used inside a lambda or by-name parameter, nor in any other location.";
/// dotty's error on `js.await` outside a `js.async` block.
const ORPHAN_AWAIT: &str = "Illegal use of js.await().\n\
    It can only be used inside a js.async {...} block, without any lambda,\n\
    by-name argument or nested method in-between.\n\
    If you compile for WebAssembly, you can allow arbitrary js.await()\n\
    calls by adding the following import:\n\
    import scala.scalajs.js.wasm.JSPI.allowOrphanJSAwait";

impl Gen<'_, '_> {
    /// Generates `js.special.forin(obj)(f)`: `obj` and `f` in fresh locals, then `f(key)` for
    /// each key of `obj` in a JS `for (key in obj)`.
    pub fn gen_for_in(&mut self, args: &[TNodeId], pos: &Position) -> Result<Tree> {
        let (obj, f) = (self.gen_expr(args[0])?, self.gen_expr(args[1])?);
        let (obj, obj_ref) = self.any_temp("obj", obj, pos)?;
        let (f, f_ref) = self.any_temp("f", f, pos)?;
        let (key_var, key_ref) = self.fresh_any_local("key", pos)?;
        let body = apply_function(f_ref, vec![key_ref], pos);
        let for_in = TreeKind::ForIn { obj: Box::new(obj_ref), key_var, key_var_original_name: None, body };
        Ok(Tree::block(vec![obj, f, Tree::new(for_in, pos.clone())], pos.clone()))
    }

    /// Generates `js.special.tryCatch(body)(handler)`: `body` and `handler` in fresh locals,
    /// then `body()` in a JS `try` whose `catch (e)` returns `handler(e)`.
    pub fn gen_js_try_catch(&mut self, args: &[TNodeId], pos: &Position) -> Result<Tree> {
        let (body, handler) = (self.gen_expr(args[0])?, self.gen_expr(args[1])?);
        let (body, body_ref) = self.any_temp("body", body, pos)?;
        let (handler, handler_ref) = self.any_temp("handler", handler, pos)?;
        let (err_var, err_ref) = self.fresh_any_local("e", pos)?;
        let try_catch = TreeKind::TryCatch {
            block: apply_function(body_ref, Vec::new(), pos),
            err_var,
            err_var_original_name: None,
            handler: apply_function(handler_ref, vec![err_ref], pos),
            tpe: Type::Any,
        };
        Ok(Tree::block(vec![body, handler, Tree::new(try_catch, pos.clone())], pos.clone()))
    }

    /// Generates `js.async(body)`, whose argument is a `Function0` lambda after statements: the
    /// statements, then a call of the lambda as an async arrow function in whose body `js.await`
    /// may be used.
    pub fn gen_async(&mut self, arg: TNodeId, at: syntax::ast::Span, pos: &Position) -> Result<Tree> {
        let mut stats = Vec::new();
        let mut expr = arg;
        while let T::Block { stats: s, expr: e } = *self.l.tpd.tree(expr) {
            for &stat in self.l.tpd.items(s).to_vec().iter() {
                stats.push(self.gen_stat(stat)?);
            }
            expr = e;
        }
        let T::Closure { meth, .. } = *self.l.tpd.tree(expr) else {
            return unsupported(at, "js.async of other than a lambda on Scala.js");
        };
        let target = self.l.tpd.sym(meth).expect("a closure's method");
        self.await_methods.insert(target);
        let lambda = self.gen_closure(expr)?;
        let TreeKind::NewLambda { fun, .. } = lambda.kind else {
            return unsupported(at, "js.async of other than a Function0 lambda on Scala.js");
        };
        let TreeKind::Closure(mut closure) = fun.kind else { unreachable!("a lambda's closure") };
        if !closure.params.is_empty() || closure.result_type != Type::Any {
            return unsupported(at, "js.async of other than a Function0 lambda on Scala.js");
        }
        closure.flags = ClosureFlags::ARROW.with_async();
        let closure = Tree::new(TreeKind::Closure(closure), pos.clone());
        stats.push(*apply_function(closure, Vec::new(), pos));
        Ok(Tree::block(stats, pos.clone()))
    }

    /// Generates `js.await(promise)(permit)`: JS `await` of `promise`. Outside the body of a
    /// `js.async` lambda it is dotty's error, unless `permit` is `allowOrphanJSAwait`.
    pub fn gen_await(&mut self, args: &[TNodeId], at: syntax::ast::Span, pos: &Position) -> Result<Tree> {
        let promise = self.gen_expr(args[0])?;
        let allowed = self.method.is_some_and(|m| self.await_methods.contains(&m));
        let permit = args.get(1).map(|&p| self.l.tpd.tpe(p));
        let orphan_allowed = permit
            .and_then(|t| self.l.u.class_symbol(t))
            .is_some_and(|c| self.l.u.full_name(c) == ALLOW_ORPHAN_AWAIT);
        if !allowed && !orphan_allowed {
            self.l.report_error(at, ORPHAN_AWAIT);
        }
        Ok(Tree::new(TreeKind::JsAwait(Box::new(promise)), pos.clone()))
    }

    /// Generates `` js.`new`.target ``; outside the constructor of a non-native JS class it is
    /// dotty's error.
    pub fn gen_new_target(&mut self, at: syntax::ast::Span, pos: &Position) -> Tree {
        let in_constructor = self.method.is_some_and(|m| self.l.u.is_constructor(m));
        if !(in_constructor && self.class.is_some_and(|c| self.is_non_native_js_class(c))) {
            self.l.report_error(at, ILLEGAL_NEW_TARGET);
        }
        Tree::new(TreeKind::JsNewTarget, pos.clone())
    }

    /// Defines fresh local `name` of type `any` holding `value`, and returns the definition and a
    /// reference to it.
    fn any_temp(&mut self, name: &str, value: Tree, pos: &Position) -> Result<(Tree, Tree)> {
        let rhs = Box::new(value);
        let (ident, var) = self.fresh_any_local(name, pos)?;
        let def = TreeKind::VarDef { name: ident, original_name: None, vtpe: Type::Any, mutable: false, rhs };
        Ok((Tree::new(def, pos.clone()), var))
    }

    /// Names fresh local `name` of type `any`, and returns its identifier and a reference to it.
    fn fresh_any_local(&mut self, name: &str, pos: &Position) -> Result<(LocalIdent, Tree)> {
        let name = ir(LocalName::new(self.locals.fresh(Some(name))))?;
        let var = Tree::new(TreeKind::VarRef { name: name.clone(), tpe: Type::Any }, pos.clone());
        Ok((LocalIdent { name, pos: pos.clone() }, var))
    }
}

/// Calls JS function `fun` with `args`.
fn apply_function(fun: Tree, args: Vec<Tree>, pos: &Position) -> Box<Tree> {
    let args = args.into_iter().map(TreeOrJsSpread::Tree).collect();
    Box::new(Tree::new(TreeKind::JsFunctionApply { fun: Box::new(fun), args }, pos.clone()))
}
