// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/ExplicitJSClasses.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! `js.constructorOf[C]` and `js.ConstructorTag.materialize[C]` checked and rewritten to calls of
//! the Scala.js runtime the backend loads `C`'s constructor for.

use crate::Lower;
use crate::phases::walk::children;
use syntax::ast::Span;
use syntax::diag::{Message, MessageId};
use tasty::{SymbolId, Type};
use typer::tpd::{TNodeId, Tree};

/// The object class of `js.constructorOf`.
const JS_PACKAGE: &str = "scala.scalajs.js.package$";
/// The object class of `js.ConstructorTag.materialize`.
const CONSTRUCTOR_TAG: &str = "scala.scalajs.js.ConstructorTag$";
/// The class of the Scala.js runtime's package object.
const RUNTIME_PACKAGE: &str = "scala.scalajs.runtime.package$";
const CONSTRUCTOR_OF: &str = "constructorOf";
const MATERIALIZE: &str = "materialize";
/// The runtime method wrapping a JS constructor in a `js.ConstructorTag`.
const NEW_CONSTRUCTOR_TAG: &str = "newConstructorTag";
/// dotty's error id `NotClassTypeID`.
const NOT_CLASS_TYPE: u16 = 170;
/// The message kind of `NotClassType`, a `TypeMsg`.
const TYPE_KIND: &str = "Type";

/// What a type application of unit `root` makes.
#[derive(Clone, Copy, PartialEq)]
enum Made {
    ConstructorOf,
    ConstructorTag,
}

/// Checks `js.constructorOf[C]` and `js.ConstructorTag.materialize[C]` in unit `root` (dotty's
/// `validateJSConstructorOf`): `C` a class, not a trait or an object. Rewrites the first to
/// `runtime.constructorOf(classOf[C])` (dotty's `genJSConstructorOf` of a static class) and the
/// second to `runtime.newConstructorTag[C](runtime.constructorOf(classOf[C]))`.
pub fn rewrite(l: &mut Lower, root: TNodeId) {
    let applies = l.tpd.fold(Vec::new(), root, &mut |mut out, p| {
        for t in children(l.tpd, p) {
            if let Tree::TypeApply { fun, args } = *l.tpd.tree(t)
                && let &[targ] = l.tpd.items(args)
            {
                out.push((p, t, fun, targ));
            }
        }
        out
    });
    for (parent, t, fun, targ) in applies {
        let Some(made) = l.tpd.sym(fun).and_then(|m| made(l, m)) else { continue };
        check_class(l, targ);
        let span = l.tpd.span(t);
        let ctor = constructor_of(l, l.tpd.tpe(targ));
        let call = match made {
            Made::ConstructorOf => ctor,
            Made::ConstructorTag => {
                let new_tag = runtime_method(l, NEW_CONSTRUCTOR_TAG);
                let call = l.static_call(new_tag, &[ctor]);
                l.with_span(call, span)
            }
        };
        let (tree, span, sym) = (l.tpd.tree(call).clone(), l.tpd.span(call), l.tpd.sym(call));
        let node = l.tpd.get_mut(t);
        (node.tree, node.span, node.sym) = (tree, span, sym);
        if made == Made::ConstructorOf {
            let start = l.copied_child_start(parent, t);
            l.positioned_from(t, start);
        }
    }
}

/// Tells what method `m` makes, if it is `js.constructorOf` or `js.ConstructorTag.materialize`.
fn made(l: &mut Lower, m: SymbolId) -> Option<Made> {
    let owner = l.u.full_name(l.u.symbol(m).owner?);
    match (owner.as_str(), l.u.symbol(m).name.as_str()) {
        (JS_PACKAGE, CONSTRUCTOR_OF) => Some(Made::ConstructorOf),
        (CONSTRUCTOR_TAG, MATERIALIZE) => Some(Made::ConstructorTag),
        _ => None,
    }
}

/// Reports type argument `targ` unless it is a class type (dotty's `checkClassType`), and if it is
/// a trait (dotty's `validateJSConstructorOf`).
fn check_class(l: &mut Lower, targ: TNodeId) {
    let tpe = l.tpd.tpe(targ);
    let mut dealiased = l.u.dealias(tpe);
    if let Type::Applied(tycon, _) = *l.u.ty(dealiased) {
        dealiased = tycon;
    }
    let class = l.u.sym_of(dealiased).filter(|&s| l.u.is_class(s));
    let shown = l.u.show_user(tpe);
    let message = match class {
        None => {
            let id = MessageId { code: NOT_CLASS_TYPE, kind: TYPE_KIND, explained: true };
            Message { text: format!("{shown} is not a class type"), id: Some(id) }
        }
        Some(c) if l.u.is_trait(c) => format!("non-trait class type required but {shown} found").into(),
        Some(_) => return,
    };
    l.report_error(l.tpd.span(targ), message);
}

/// `runtime.constructorOf(classOf[tpe])`, without spans, as dotty makes it.
pub fn constructor_of(l: &mut Lower, tpe: tasty::TypeId) -> TNodeId {
    let class = l.u.class_ref(tasty::defn::CLASS);
    let class = l.u.class_symbol(class).expect("java.lang.Class");
    let class = crate::definitions::applied(l.u, class, vec![tpe]);
    let literal = l.tpd.node(Tree::ClassLiteral { tpe }, Span::NONE, Some(class), None);
    let ctor_of = runtime_method(l, CONSTRUCTOR_OF);
    l.static_call(ctor_of, &[literal])
}

/// `js.constructorOf[tpe]`, without spans, which `rewrite` rewrites (dotty's `genProxyDefDef` of a
/// JS class).
pub fn js_constructor_of(l: &mut Lower, tpe: tasty::TypeId) -> TNodeId {
    let js = l.u.class_of_binary_name(JS_PACKAGE).expect("the js package object");
    let methods = l.u.decl(js, CONSTRUCTOR_OF).unwrap_or_default();
    let &[m] = methods.as_slice() else { unreachable!("one js.constructorOf") };
    let fun = l.ident(m, Span::NONE);
    let targ = l.type_tree(tpe, Span::NONE);
    let info = l.u.info(m);
    let result = l.u.result_type(info);
    l.build().type_apply(fun, &[targ], result, Span::NONE)
}

/// The method of the Scala.js runtime's package object named `name`.
pub fn runtime_method(l: &mut Lower, name: &str) -> SymbolId {
    let runtime = l.u.class_of_binary_name(RUNTIME_PACKAGE).expect("the Scala.js runtime");
    let methods = l.u.decl(runtime, name).unwrap_or_default();
    let &[m] = methods.as_slice() else { unreachable!("one Scala.js runtime method {name}") };
    m
}
