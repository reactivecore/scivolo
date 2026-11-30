// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The checks of lambdas implementing a JS type (dotty's `transformStatOrExpr` case of
//! `Closure`).

use super::{JS_NAME, JS_NATIVE, is_js_type};
use crate::Lower;
use crate::phases::sam::{abstract_methods, extends_js_function};
use names::nme;
use typer::tpd::{TNodeId, Tree};

/// Reports each lambda of unit `root` whose single abstract method type is a JS type but a
/// trait extending `js.Function`, not native, whose method is `apply` without `@JSName`, as
/// `val f: js.Object { def foo(x: Int): Int } = x => x`.
pub fn check(l: &mut Lower, root: TNodeId) {
    let closures = l.tpd.fold(Vec::new(), root, &mut |mut out, t| {
        if let Tree::Closure { tpt: Some(tpt), .. } = *l.tpd.tree(t) {
            out.push((t, tpt));
        }
        out
    });
    for (t, tpt) in closures {
        let tpe = l.tpd.tpe(tpt);
        let Some(c) = l.u.class_symbol(tpe) else { continue };
        if !is_js_type(l, c) {
            continue;
        }
        let reason = if !l.u.is_trait(c) || !extends_js_function(l, c) {
            "it is not a trait extending js.Function. Use an anonymous class instead."
        } else if l.u.is_annotated(c, JS_NATIVE) {
            "it is a native JS type. It is not possible to directly implement it."
        } else if !abstract_methods(l, c)
            .into_iter()
            .any(|m| l.u.symbol(m).name == nme::APPLY && !l.u.is_annotated(m, JS_NAME))
        {
            "its single abstract method is not named `apply`. Use an anonymous class instead."
        } else {
            continue;
        };
        let full = l.u.full_name(c);
        let message = format!(
            "Using an anonymous function as a SAM for the JavaScript type {full} is not allowed because {reason}"
        );
        l.report_error(l.tpd.span(t), message);
    }
}
