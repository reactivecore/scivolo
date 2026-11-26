// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//   compiler/src/dotty/tools/backend/sjs/JSPrimitives.scala
//! The primitives of the Scala.js library (dotty's `JSPrimitives`, `genJSPrimitive`).

use super::{Gen, ir, unsupported};
use lower::Result;
use sjsir::{ClassName, JsBinaryOp, JsUnaryOp, Position, Tree, TreeKind, TreeOrJsSpread, Type, UnaryOp};
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree as T};

/// What a call of a Scala.js primitive does (dotty's `JSPrimitives` codes).
#[derive(Clone, Copy, PartialEq, Eq)]
enum JsPrimitive {
    /// `js.Dynamic.newInstance(c)(args)`.
    DynNew,
    /// `js.Array(elems)`.
    ArrCreate,
    TypeOf,
    /// `js.native` outside a facade.
    Native,
    StrictEq,
    In,
    InstanceOf,
    Delete,
    ForIn,
    TryCatch,
    Debugger,
    LinkTimeIf,
    Async,
    Await,
    /// `` js.`new`.target ``.
    NewTarget,
    /// `` js.`import`(specifier) ``.
    Import,
    ImportMeta,
    Throw,
    WrapAsThrowable,
    UnwrapFromThrowable,
    /// `js.|.from` and `js.|.fromTypeConstructor`: their first argument.
    UnionFrom,
    /// `runtime.constructorOf(classOf[C])`.
    ConstructorOf,
    /// `runtime.createInnerJSClass(classOf[C], superClass)` and
    /// `runtime.createLocalJSClass(classOf[C], superClass, fakeNews)`.
    CreateJsClass,
    /// `runtime.withContextualJSClassValue(jsclass, inner)`.
    WithContextualJsClassValue,
    /// `runtime.dynamicImport(thunk)`.
    DynamicImport,
    /// A primitive this backend does not generate yet.
    Refused,
}

/// The Scala.js primitives: the object class and name of each method, and what it does.
const PRIMITIVES: [(&str, &str, JsPrimitive); 30] = [
    ("scala.scalajs.js.Dynamic$", "newInstance", JsPrimitive::DynNew),
    ("scala.scalajs.js.Array$", "apply", JsPrimitive::ArrCreate),
    ("scala.scalajs.js.package$", "typeOf", JsPrimitive::TypeOf),
    ("scala.scalajs.js.package$", "native", JsPrimitive::Native),
    ("scala.scalajs.js.package$", "constructorOf", JsPrimitive::Refused),
    ("scala.scalajs.js.ConstructorTag$", "materialize", JsPrimitive::Refused),
    ("scala.scalajs.js.package$", "async", JsPrimitive::Async),
    ("scala.scalajs.js.package$", "await", JsPrimitive::Await),
    ("scala.scalajs.js.package$", "dynamicImport", JsPrimitive::Refused),
    ("scala.scalajs.js.new$", "target", JsPrimitive::NewTarget),
    ("scala.scalajs.js.import$", "apply", JsPrimitive::Import),
    ("scala.scalajs.js.import$", "meta", JsPrimitive::ImportMeta),
    ("scala.scalajs.runtime.package$", "constructorOf", JsPrimitive::ConstructorOf),
    ("scala.scalajs.runtime.package$", "createInnerJSClass", JsPrimitive::CreateJsClass),
    ("scala.scalajs.runtime.package$", "createLocalJSClass", JsPrimitive::CreateJsClass),
    ("scala.scalajs.runtime.package$", "withContextualJSClassValue", JsPrimitive::WithContextualJsClassValue),
    ("scala.scalajs.runtime.package$", "dynamicImport", JsPrimitive::DynamicImport),
    ("scala.scalajs.js.special.package$", "strictEquals", JsPrimitive::StrictEq),
    ("scala.scalajs.js.special.package$", "in", JsPrimitive::In),
    ("scala.scalajs.js.special.package$", "instanceof", JsPrimitive::InstanceOf),
    ("scala.scalajs.js.special.package$", "delete", JsPrimitive::Delete),
    ("scala.scalajs.js.special.package$", "forin", JsPrimitive::ForIn),
    ("scala.scalajs.js.special.package$", "throw", JsPrimitive::Throw),
    ("scala.scalajs.js.special.package$", "tryCatch", JsPrimitive::TryCatch),
    ("scala.scalajs.js.special.package$", "wrapAsThrowable", JsPrimitive::WrapAsThrowable),
    ("scala.scalajs.js.special.package$", "unwrapFromThrowable", JsPrimitive::UnwrapFromThrowable),
    ("scala.scalajs.js.special.package$", "debugger", JsPrimitive::Debugger),
    ("scala.scalajs.js.|$", "from", JsPrimitive::UnionFrom),
    ("scala.scalajs.js.|$", "fromTypeConstructor", JsPrimitive::UnionFrom),
    ("scala.scalajs.LinkingInfo$", "linkTimeIf", JsPrimitive::LinkTimeIf),
];

/// The class `typeof` gives an instance of.
const STRING_CLASS: &str = "java.lang.String";
/// dotty's error on `js.native` outside a facade type.
const NATIVE_OUTSIDE_FACADE: &str = "js.native may only be used as stub implementation in facade types";
/// dotty's error on `js.new.target` outside the constructor of a JS class.
const ILLEGAL_NEW_TARGET: &str = "Illegal use of js.`new`.target.\nIt can only be used in the constructor of a JS class, as a statement or in the rhs of a val or var.\nIt cannot be used inside a lambda or by-name parameter, nor in any other location.";

impl Gen<'_, '_> {
    /// Generates call `t` if it calls a Scala.js primitive (dotty's `genJSPrimitive`); `None`
    /// for another call, `stat` if it is a statement. `js.native` outside a facade and
    /// `js.new.target` outside the constructor of a JS class are dotty's errors. Refuses the
    /// calls `PrepJSInterop` rewrites, left unrewritten.
    pub fn gen_js_primitive(&mut self, t: TNodeId, stat: bool) -> Result<Option<Tree>> {
        let T::Apply { fun, args } = *self.l.tpd.tree(t) else { return Ok(None) };
        let fun = self.called_fun(fun);
        let Some(m) = self.l.tpd.sym(fun) else { return Ok(None) };
        let Some(code) = self.js_primitive(m) else { return Ok(None) };
        let args = self.l.tpd.items(args).to_vec();
        let (at, pos) = (self.l.tpd.span(t), self.pos_of(t));
        let tree = |kind| Tree::new(kind, pos.clone());
        Ok(Some(match code {
            JsPrimitive::DynNew => {
                let mut args = self.gen_js_args(m, &args, &pos)?.into_iter();
                let Some(TreeOrJsSpread::Tree(ctor)) = args.next() else { unreachable!("a JS class") };
                tree(TreeKind::JsNew { ctor: Box::new(ctor), args: args.collect() })
            }
            JsPrimitive::ArrCreate => tree(TreeKind::JsArrayConstr(self.gen_js_args(m, &args, &pos)?)),
            JsPrimitive::TypeOf => {
                let arg = self.gen_expr(args[0])?;
                let typeof_ = match arg.kind {
                    TreeKind::JsGlobalRef(_) => TreeKind::JsTypeOfGlobalRef(Box::new(arg)),
                    _ => TreeKind::JsUnaryOp { op: JsUnaryOp::Typeof, lhs: Box::new(arg) },
                };
                let string =
                    Type::Class { name: ir(ClassName::new(STRING_CLASS))?, nullable: true, exact: false };
                tree(TreeKind::AsInstanceOf { expr: Box::new(tree(typeof_)), tpe: string })
            }
            JsPrimitive::Native => {
                self.l.report_error(at, NATIVE_OUTSIDE_FACADE);
                tree(TreeKind::Undefined)
            }
            JsPrimitive::StrictEq => self.js_binary(JsBinaryOp::StrictEq, &args, &pos)?,
            JsPrimitive::In => boolean(self.js_binary(JsBinaryOp::In, &args, &pos)?, &pos),
            JsPrimitive::InstanceOf => boolean(self.js_binary(JsBinaryOp::Instanceof, &args, &pos)?, &pos),
            JsPrimitive::Delete => {
                let (qualifier, item) =
                    (Box::new(self.gen_expr(args[0])?), Box::new(self.gen_expr(args[1])?));
                tree(TreeKind::JsDelete { qualifier, item })
            }
            JsPrimitive::ForIn => self.gen_for_in(&args, &pos)?,
            JsPrimitive::TryCatch => self.gen_js_try_catch(&args, &pos)?,
            JsPrimitive::Debugger => tree(TreeKind::Debugger),
            JsPrimitive::LinkTimeIf => self.gen_link_time_if(t, &args, stat)?,
            JsPrimitive::Async => self.gen_async(args[0], at, &pos)?,
            JsPrimitive::Await => self.gen_await(&args, at, &pos)?,
            JsPrimitive::Throw => unary(UnaryOp::Throw, self.gen_expr(args[0])?, &pos),
            JsPrimitive::WrapAsThrowable => unary(UnaryOp::WrapAsThrowable, self.gen_expr(args[0])?, &pos),
            JsPrimitive::UnwrapFromThrowable => {
                let checked = unary(UnaryOp::CheckNotNull, self.gen_expr(args[0])?, &pos);
                unary(UnaryOp::UnwrapFromThrowable, checked, &pos)
            }
            JsPrimitive::UnionFrom => self.gen_expr(args[0])?,
            JsPrimitive::ConstructorOf => self.gen_constructor_of(args[0], (at, pos.clone()))?,
            JsPrimitive::CreateJsClass => self.gen_create_js_class(&args, (at, pos.clone()))?,
            JsPrimitive::WithContextualJsClassValue => {
                let value = self.gen_expr(args[0])?;
                let outer = self.contextual_js_class.replace(value);
                let inner = self.gen_expr(args[1]);
                self.contextual_js_class = outer;
                inner?
            }
            JsPrimitive::Import => tree(TreeKind::JsImportCall(Box::new(self.gen_expr(args[0])?))),
            JsPrimitive::ImportMeta => tree(TreeKind::JsImportMeta),
            JsPrimitive::NewTarget => {
                let in_js_ctor = self.method.is_some_and(|m| self.is_class_constructor(m))
                    && self.class.is_some_and(|c| self.is_non_native_js_class(c));
                if !in_js_ctor {
                    self.l.report_error(at, ILLEGAL_NEW_TARGET);
                }
                tree(TreeKind::JsNewTarget)
            }
            JsPrimitive::DynamicImport => self.gen_dynamic_import(args[0], &pos)?,
            JsPrimitive::Refused => {
                let name = self.l.u.symbol(m).name.clone();
                return unsupported(at, format!("the Scala.js primitive `{name}`"));
            }
        }))
    }

    /// Classifies method `m` if it is a Scala.js primitive.
    /// Tells whether method `m` is `js.native`.
    pub fn is_js_native_stub(&mut self, m: SymbolId) -> bool {
        self.js_primitive(m) == Some(JsPrimitive::Native)
    }

    fn js_primitive(&mut self, m: SymbolId) -> Option<JsPrimitive> {
        let owner = self.l.u.symbol(m).owner?;
        let name = self.l.u.symbol(m).name.clone();
        let owner = self.l.u.full_name(owner);
        PRIMITIVES.iter().find(|(o, n, _)| *o == owner && *n == name).map(|p| p.2)
    }

    /// Applies JS binary operator `op` to the two `args`.
    fn js_binary(&mut self, op: JsBinaryOp, args: &[TNodeId], pos: &Position) -> Result<Tree> {
        let (lhs, rhs) = (Box::new(self.gen_expr(args[0])?), Box::new(self.gen_expr(args[1])?));
        Ok(Tree::new(TreeKind::JsBinaryOp { op, lhs, rhs }, pos.clone()))
    }
}

/// Casts JS value `t` to a boolean.
fn boolean(t: Tree, pos: &Position) -> Tree {
    Tree::new(TreeKind::AsInstanceOf { expr: Box::new(t), tpe: Type::Boolean }, pos.clone())
}

/// Applies unary operator `op` to `lhs`.
fn unary(op: UnaryOp, lhs: Tree, pos: &Position) -> Tree {
    Tree::new(TreeKind::UnaryOp { op, lhs: Box::new(lhs) }, pos.clone())
}
