// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/ExplicitJSClasses.scala
//! The type tests and constructors of inner and local JS classes through their JS class values
//! (dotty's `ExplicitJSClasses`, steps (D) and (F)).

use super::constructor_of::runtime_method;
use super::explicit_locals::LocalClassValues;
use super::explicit_news::nested_class_value;
use crate::Lower;
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::{TNodeId, Tree};

/// The object class of `js.special.instanceof`.
const SPECIAL_PACKAGE: &str = "scala.scalajs.js.special.package$";
const INSTANCEOF: &str = "instanceof";
/// The runtime method loading the constructor of a JS class.
const CONSTRUCTOR_OF: &str = "constructorOf";

/// Rewrites, in unit `root`, `x.isInstanceOf[C]` of an inner or local JS class `C` to
/// `js.special.instanceof(x, value)` and `runtime.constructorOf(classOf[C])` to `value`, the JS
/// class value of `C` (dotty's `transformTypeApply`), the call at the start of `x`, the value at
/// the start of the tree.
pub fn rewrite(l: &mut Lower, root: TNodeId, locals: &LocalClassValues) {
    let constructor_of = runtime_method(l, CONSTRUCTOR_OF);
    let trees = l.tpd.fold(Vec::new(), root, &mut |mut out, t| {
        if matches!(l.tpd.tree(t), Tree::TypeApply { .. } | Tree::Apply { .. }) {
            out.push(t);
        }
        out
    });
    for t in trees {
        let at = l.tpd.span(t);
        let start = Span::new(at.start(), at.end(), at.start());
        match *l.tpd.tree(t) {
            Tree::TypeApply { fun, args } if l.tpd.sym(fun) == Some(l.defs.is_instance_of) => {
                let Tree::Select { qualifier, .. } = *l.tpd.tree(fun) else { continue };
                let &[targ] = l.tpd.items(args) else { continue };
                let after = Span::at(l.tpd.span(qualifier).end());
                let Some(value) = nested_class_value(l, l.tpd.tpe(targ), locals, after) else { continue };
                let instanceof = special_method(l, INSTANCEOF);
                let call = l.static_call(instanceof, &[qualifier, value]);
                let from =
                    Some(l.tpd.span(qualifier)).filter(|s| s.exists()).map_or(at.start(), |s| s.start());
                let call = l.with_span(call, Span::new(from, at.end(), from));
                l.copy_node(t, call);
            }
            Tree::Apply { fun, args } if l.tpd.sym(fun) == Some(constructor_of) => {
                let &[literal] = l.tpd.items(args) else { continue };
                let Tree::ClassLiteral { tpe } = *l.tpd.tree(literal) else { continue };
                let Some(value) = nested_class_value(l, tpe, locals, start) else { continue };
                l.copy_node(t, value);
            }
            _ => {}
        }
    }
}

/// The method of `js.special` named `name`.
fn special_method(l: &mut Lower, name: &str) -> SymbolId {
    let special = l.u.class_of_binary_name(SPECIAL_PACKAGE).expect("js.special");
    l.u.decls_named(special, name)[0]
}
