// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Instances of JS classes: their creation and type tests (dotty's `genNewJSClass`,
//! `genLoadJSConstructor`, the JS case of `genIsInstanceOf`), and their constructors as values.

use super::{Gen, unsupported};
use lower::{Known, Result};
use sjsir::{JsBinaryOp, Position, Tree, TreeKind, Type};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree as T};

impl Gen<'_, '_> {
    /// Generates `new` of JS class `class` with constructor `ctor` and `args` (dotty's
    /// `genNewJSClass` of a static class): `{}` and `[]` for `js.Object` and `js.Array` without
    /// arguments, else `new` of its constructor.
    pub fn gen_new_js(
        &mut self,
        class: SymbolId,
        ctor: SymbolId,
        args: &[TNodeId],
        (at, pos): (Span, Position),
    ) -> Result<Tree> {
        if args.is_empty() && self.l.is_known(class, Known::JsObject) {
            return Ok(Tree::new(TreeKind::JsObjectConstr(Vec::new()), pos));
        }
        if args.is_empty() && self.l.is_known(class, Known::JsArray) {
            return Ok(Tree::new(TreeKind::JsArrayConstr(Vec::new()), pos));
        }
        let owner = self.l.u.symbol(class).owner.expect("a class's owner");
        let (ctor_value, args) = match self.contextual_js_class.clone() {
            Some(value) if !self.l.u.is_static_owner(owner) => {
                if self.repeated_params(ctor).contains(&true) {
                    return unsupported(at, "a repeated parameter of a nested JS class on Scala.js");
                }
                let info = self.l.u.info(ctor);
                let params = self.l.u.method_clauses(info).into_iter().flat_map(|(_, ps)| ps);
                let outer: Vec<bool> = params.map(|(n, _)| self.l.u.name(n) == names::nme::OUTER).collect();
                let kept = args.iter().enumerate().filter(|(i, _)| !outer.get(*i).copied().unwrap_or(false));
                let kept: Vec<TNodeId> = kept.map(|(_, &a)| a).collect();
                (value, self.gen_js_args(ctor, &kept)?)
            }
            _ => (self.load_js_constructor(class, at, &pos)?, self.gen_js_args(ctor, args)?),
        };
        let ctor = ctor_value;
        Ok(Tree::new(TreeKind::JsNew { ctor: Box::new(ctor), args }, pos))
    }

    /// Generates `runtime.createInnerJSClass(classOf[C], superClass)` of arguments `args`
    /// (dotty's `genJSPrimitive` of `CREATE_INNER_JS_CLASS`): the JS class value of inner class
    /// `C`, capturing its super class and `this` once per constructor taking an outer instance.
    pub fn gen_create_inner_js_class(
        &mut self,
        args: &[TNodeId],
        (at, pos): (Span, Position),
    ) -> Result<Tree> {
        let T::ClassLiteral { tpe } = *self.l.tpd.tree(args[0]) else {
            return unsupported(at, "runtime.createInnerJSClass of other than a class literal on Scala.js");
        };
        let class = self.l.u.class_symbol(tpe).expect("an inner JS class");
        let mut capture_values = vec![self.gen_expr(args[1])?];
        for ctor in self.l.u.decls_named(class, names::nme::CONSTRUCTOR) {
            if !self.l.u.erased_method(ctor).0.is_empty() {
                capture_values.push(self.gen_this(pos.clone()));
            }
        }
        let class_name = self.class_name(class)?;
        Ok(Tree::new(TreeKind::CreateJsClass { class_name, capture_values }, pos))
    }

    /// Loads the constructor of JS class `class` (dotty's `genLoadJSConstructor`); refuses a
    /// class of no static owner.
    pub fn load_js_constructor(&mut self, class: SymbolId, at: Span, pos: &Position) -> Result<Tree> {
        if !self.l.u.is_static_owner(self.l.u.symbol(class).owner.expect("a class's owner")) {
            return unsupported(at, "a nested JS class on Scala.js");
        }
        Ok(Tree::new(TreeKind::LoadJsConstructor(self.class_name(class)?), pos.clone()))
    }

    /// Generates `runtime.constructorOf(classOf[C])` of argument `arg` (dotty's
    /// `resolveReifiedJSClassSym` and `genLoadJSConstructor`): the constructor of class `C`.
    /// Refuses a class an object or a trait, which dotty reported.
    pub fn gen_constructor_of(&mut self, arg: TNodeId, (at, pos): (Span, Position)) -> Result<Tree> {
        let T::ClassLiteral { tpe } = *self.l.tpd.tree(arg) else {
            return unsupported(at, "runtime.constructorOf of other than a class literal on Scala.js");
        };
        let dealiased = self.l.u.dealias(tpe);
        let class = self.l.u.sym_of(dealiased).filter(|&c| self.l.u.is_class(c));
        let Some(class) = class.filter(|&c| !self.l.u.is_trait(c) && !self.l.u.is_module_class(c)) else {
            return unsupported(at, "js.constructorOf of a type other than a class on Scala.js");
        };
        self.load_js_constructor(class, at, &pos)
    }

    /// Tests whether `value` is an instance of JS type of binary name `binary` (dotty's
    /// `genIsInstanceOf`) at `at`: `instanceof` its constructor; a JS trait is dotty's error.
    pub fn js_instance_of(&mut self, value: Tree, binary: &str, (at, pos): (Span, Position)) -> Result<Tree> {
        let class = self.l.u.class_of_binary_name(binary).expect("a JS type's class");
        if self.l.u.is_trait(class) {
            let name = self.l.u.full_name(class);
            self.l.report_error(at, format!("isInstanceOf[{name}] not supported because it is a JS trait"));
            return Ok(Tree::new(TreeKind::BooleanLiteral(true), pos));
        }
        let rhs = Box::new(self.load_js_constructor(class, at, &pos)?);
        let test = TreeKind::JsBinaryOp { op: JsBinaryOp::Instanceof, lhs: Box::new(value), rhs };
        let test = Box::new(Tree::new(test, pos.clone()));
        Ok(Tree::new(TreeKind::AsInstanceOf { expr: test, tpe: Type::Boolean }, pos))
    }
}
