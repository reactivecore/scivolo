// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/PrepJSInterop.scala
//! The checks of `PrepJSInterop` on native JS classes, objects and traits and their members,
//! reported as dotty reports them.

use crate::{Known, Lower};
use names::name_kinds::{DEFAULT_GETTER, SETTER_SUFFIX};
use names::nme;
use syntax::ast::Span;
use tasty::SymbolId;
use tasty::tags::{PARAM, SYNTHETIC};
use typer::tpd::{TNodeId, Tree};

/// The annotation of native JS types, `@js.native`, a class of the package object, and the stub
/// of native JS members, `js.native`, a method of the same name.
const JS_NATIVE: &str = "scala.scalajs.js.package$.native";
const JS_GLOBAL: &str = "scala.scalajs.js.annotation.JSGlobal";
const JS_IMPORT: &str = "scala.scalajs.js.annotation.JSImport";
const JS_GLOBAL_SCOPE: &str = "scala.scalajs.js.annotation.JSGlobalScope";
const JS_NAME: &str = "scala.scalajs.js.annotation.JSName";
/// The annotations saying where JS has a native class or object, with their simple names.
const LOAD_SPECS: [(&str, &str); 3] =
    [(JS_GLOBAL, "JSGlobal"), (JS_IMPORT, "JSImport"), (JS_GLOBAL_SCOPE, "JSGlobalScope")];

/// The identifiers no reference of the global scope may name, but `this` (Scala.js's
/// `JSGlobalRef.ReservedJSIdentifierNames`).
pub const RESERVED_JS_IDENTIFIERS: [&str; 46] = [
    "arguments",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "let",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "static",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
];

/// Tells whether a JS global reference may name `name` (Scala.js's `isValidJSGlobalRefName`):
/// `this`, or an identifier of ASCII letters, digits, `$` and `_` not reserved.
pub fn is_valid_js_global_ref_name(name: &str) -> bool {
    let start = |c: char| c.is_ascii_alphabetic() || c == '$' || c == '_';
    let part = |c: char| start(c) || c.is_ascii_digit();
    let identifier = name.chars().next().is_some_and(start) && name.chars().all(part);
    name == "this" || identifier && !RESERVED_JS_IDENTIFIERS.contains(&name)
}

/// Reports the errors of `PrepJSInterop` on the class definitions of unit `root`: `@js.native` on
/// a local class or one not extending `js.Any`, the load spec annotations of native JS types
/// (`checkJSNativeDefinition`, `checkJSNativeLoadSpecOf`) and on other classes
/// (`checkJSNativeSpecificAnnotsOnNonJSNative`), and the members of native JS types that do not
/// call `js.native` (`checkRHSCallsJSNative`).
pub fn check(l: &mut Lower, root: TNodeId) {
    let classes = l.tpd.fold(Vec::new(), root, &mut |mut out, t| {
        if let Tree::TypeDef { .. } = l.tpd.tree(t)
            && let Some(c) = l.tpd.sym(t)
            && l.u.is_class(c)
        {
            out.push((t, c));
        }
        out
    });
    for (td, c) in classes.into_iter().rev() {
        let at = l.tpd.span(td);
        if !l.u.is_annotated(c, JS_NATIVE) {
            for (annot, message) in [
                (JS_GLOBAL, "@JSGlobal can only be used on native JS definitions (with @js.native)."),
                (JS_IMPORT, "@JSImport can only be used on native JS definitions (with @js.native)."),
                (JS_GLOBAL_SCOPE, "@JSGlobalScope can only be used on native JS objects (with @js.native)."),
            ] {
                if l.u.is_annotated(c, annot) {
                    l.report_error(at, message);
                }
            }
            continue;
        }
        if l.u.is_local(c) {
            l.report_error(at, "@js.native is not allowed on local definitions");
        } else if !is_js_type(l, c) {
            l.report_error(
                at,
                "Classes, traits and objects not extending js.Any may not have an @js.native annotation",
            );
        } else if l.u.is_trait(c) {
            for (annot, name) in LOAD_SPECS {
                if l.u.is_annotated(c, annot) {
                    l.report_error(at, format!("Traits may not have an @{name} annotation."));
                }
            }
        } else {
            check_load_spec(l, c, at);
        }
        check_members(l, td);
    }
}

/// Tells whether class `c` extends `js.Any`.
fn is_js_type(l: &mut Lower, c: SymbolId) -> bool {
    l.u.linearization(c).iter().any(|&b| l.is_known(b, Known::JsAny))
}

/// Checks where JS has native class or object `c` defined at `at` (dotty's
/// `checkJSNativeLoadSpecOf`, `checkAndGetJSNativeLoadingSpecAnnotOf`).
fn check_load_spec(l: &mut Lower, c: SymbolId, at: Span) {
    let owner = l.u.symbol(c).owner.expect("a class's owner");
    if l.u.is_class(owner) && l.u.is_annotated(owner, JS_NATIVE) {
        for (annot, name) in LOAD_SPECS {
            if l.u.is_annotated(c, annot) {
                l.report_error(
                    at,
                    format!("Nested JS classes and objects cannot have an @{name} annotation."),
                );
            }
        }
        return;
    }
    if l.u.is_annotated(c, JS_NAME) {
        l.report_error(at, "@JSName can only be used on members of JS types.");
    }
    let module = l.u.is_module_class(c);
    let annots: Vec<&str> =
        LOAD_SPECS.iter().filter(|(a, _)| l.u.is_annotated(c, a)).map(|(a, _)| *a).collect();
    if annots.len() != 1 {
        let message = match module {
            true => {
                "Native JS objects must have exactly one annotation among @JSGlobal, @JSImport and @JSGlobalScope."
            }
            false => {
                "Native JS classes, vals and defs must have exactly one annotation among @JSGlobal and @JSImport."
            }
        };
        l.report_error(at, message);
    }
    match annots.first().copied() {
        Some(JS_GLOBAL_SCOPE) if !module => {
            l.report_error(at, "@JSGlobalScope can only be used on native JS objects (with @js.native).");
        }
        Some(JS_GLOBAL) => check_global(l, c, at),
        _ => {}
    }
}

/// Checks the `@JSGlobal` of native class or object `c`: a literal, a name for an `apply` or a
/// setter, a valid global.
fn check_global(l: &mut Lower, c: SymbolId, at: Span) {
    let class = l.u.annotations(c).iter().copied().find(|&a| l.u.full_name(a) == JS_GLOBAL);
    let given = class.and_then(|a| l.u.annotation_strings(c, a).first().cloned());
    let name = l.u.symbol(c).name.clone();
    let name = name.strip_suffix('$').unwrap_or(&name).to_owned();
    let path = match given {
        Some(Some(path)) => path,
        Some(None) => return l.report_error(at, "The argument to @JSGlobal must be a literal string."),
        None if name == nme::APPLY => {
            return l.report_error(
                at,
                "Native JS definitions named 'apply' must have an explicit name in @JSGlobal",
            );
        }
        None if name.ends_with(SETTER_SUFFIX) => {
            let message =
                "Native JS definitions with a name ending in '_=' must have an explicit name in @JSGlobal";
            return l.report_error(at, message);
        }
        None => name,
    };
    let global = path.split('.').next().unwrap_or_default();
    if !is_valid_js_global_ref_name(global) {
        let message =
            format!("The name of a JS global variable must be a valid JS identifier (got '{global}')");
        l.report_error(at, message);
    }
}

/// Checks that the concrete members of native JS type definition `td` are `= js.native` with an
/// explicit type (dotty's `checkRHSCallsJSNative`); the constructors, parameters, setters,
/// default getters and synthetic members are not checked.
fn check_members(l: &mut Lower, td: TNodeId) {
    let Some(template) = l.tpd.class_template(td) else { return };
    for stat in l.tpd.items(template.body).to_vec() {
        let (tpt, rhs) = match *l.tpd.tree(stat) {
            Tree::DefDef { tpt, rhs: Some(rhs), .. } | Tree::ValDef { tpt, rhs: Some(rhs), .. } => (tpt, rhs),
            _ => continue,
        };
        let Some(m) = l.tpd.sym(stat) else { continue };
        let sym = l.u.symbol(m);
        let skipped = sym.flags.has(SYNTHETIC) || sym.flags.has(PARAM) || sym.name.contains(DEFAULT_GETTER);
        if skipped || sym.name.ends_with(SETTER_SUFFIX) || l.u.is_constructor(m) {
            continue;
        }
        let stub = matches!(l.tpd.tree(rhs), Tree::Select { .. } | Tree::Ident { .. })
            && l.tpd.sym(rhs).is_some_and(|s| !l.u.is_class(s) && l.u.full_name(s) == JS_NATIVE);
        if !stub {
            l.report_error(l.tpd.span(rhs), "Concrete members of JS native types may only call js.native.");
        }
        if matches!(l.tpd.tree(tpt), Tree::TypeTree { inferred: true }) {
            let name = l.u.symbol(m).name.clone();
            let message = format!("The type of {name} must be explicitly specified because it is JS native.");
            l.report_error(l.tpd.span(stat), message);
        }
    }
}
