// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The checks of calls of `js.Dynamic.literal` (dotty's `transformStatOrExpr` case of
//! `JSDynamicLiteral_applyDynamic`).

use crate::Lower;
use syntax::ast::constant::Constant;
use typer::tpd::{TNodeId, Tree};

/// The binary name of the object `js.Dynamic.literal`.
const LITERAL: &str = "scala.scalajs.js.Dynamic$literal$";
/// The methods of `js.Dynamic.literal` a dynamic call selects.
const DYNAMIC_METHODS: [&str; 2] = ["applyDynamic", "applyDynamicNamed"];
/// The one name `js.Dynamic.literal` may be called by.
const APPLY: &str = "apply";

/// Reports each call of `js.Dynamic.literal` in unit `root` but `literal(…)`, at the call:
/// `literal.foo(a = 1)` and a direct `literal.applyDynamic(name)(…)` of a name that is no literal.
pub fn check(l: &mut Lower, root: TNodeId) {
    let calls = l.tpd.fold(Vec::new(), root, &mut |mut out, t| {
        if let Tree::Apply { fun, .. } = *l.tpd.tree(t)
            && let Tree::Apply { fun: method, args } = *l.tpd.tree(fun)
            && let Some(m) = l.tpd.sym(method)
        {
            out.push((t, m, args));
        }
        out
    });
    for (t, m, args) in calls {
        let name = l.u.symbol(m).name.clone();
        let owner = l.u.symbol(m).owner.map(|o| l.u.binary_name(o));
        if !DYNAMIC_METHODS.contains(&name.as_str()) || owner.as_deref() != Some(LITERAL) {
            continue;
        }
        let at = l.tpd.span(t);
        match l.tpd.items(args) {
            [arg] => match l.tpd.tree(*arg) {
                Tree::Literal { value: Constant::String(s) } => {
                    let s = String::from_utf16_lossy(s);
                    if s != APPLY {
                        l.report_error(at, format!("js.Dynamic.literal does not have a method named {s}"));
                    }
                }
                _ => l.report_error(at, format!("js.Dynamic.literal.{name} may not be called directly")),
            },
            _ => l.report_error(at, format!("js.Dynamic.literal.{name} may not be called directly")),
        }
    }
}
