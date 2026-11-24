// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! JS objects and the global scope (dotty's `genLoadModuleOrGlobalScope`, `genExprOrGlobalScope`,
//! `genJSSelectOrGlobalRef`, `genJSMethodApplyOrGlobalRefApply`).

use super::refs::Qualifier;
use super::{Gen, unsupported};
use lower::Result;
use sjsir::{Position, Tree, TreeKind, TreeOrJsSpread};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::Tree as T;

/// The sentence dotty ends its errors on the global scope with.
const GLOBAL_SCOPE_INFO: &str =
    "\n  See https://www.scala-js.org/doc/interoperability/global-scope.html for further information.";
/// dotty's error on the global scope used as a value.
const GLOBAL_SCOPE_AS_VALUE: &str = "Loading the global scope as a value (anywhere but as the left-hand-side of a `.`-selection) is not allowed.";

/// The identifiers no reference of the global scope may name, but `this` (Scala.js's
/// `JSGlobalRef.ReservedJSIdentifierNames`).
const RESERVED_JS_IDENTIFIERS: [&str; 46] = [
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

/// The receiver of a call of a JS member: a value, or the global scope (dotty's
/// `MaybeGlobalScope`).
pub enum JsReceiver {
    Value(Box<Tree>),
    GlobalScope,
}

impl Gen<'_, '_> {
    /// Loads JS object class `c` (dotty's `genLoadModuleOrGlobalScope` of a JS type); refuses
    /// the global scope as dotty does.
    pub fn load_js_module(&mut self, c: SymbolId, at: Span, pos: Position) -> Result<Tree> {
        if self.is_global_scope(c) {
            return rule_out_global_scope(JsReceiver::GlobalScope, at);
        }
        Ok(Tree::new(TreeKind::LoadJsModule(self.class_name(c)?), pos))
    }

    /// Generates qualifier `q` of a JS member, the global scope for an object annotated
    /// `@JSGlobalScope` (dotty's `genExprOrGlobalScope`).
    pub fn gen_receiver(&mut self, q: Qualifier) -> Result<JsReceiver> {
        let module = match q {
            Qualifier::Tree(t) => match *self.l.tpd.tree(t) {
                T::Select { .. } | T::Ident { .. } => self.l.tpd.sym(t).filter(|&s| self.l.u.is_module(s)),
                _ => None,
            },
            Qualifier::Module(m) => Some(m),
            Qualifier::This(c) if self.l.u.is_module_class(c) && Some(c) != self.class => Some(c),
            Qualifier::This(_) => None,
        };
        let class = module.and_then(|m| match self.l.u.is_module_class(m) {
            true => Some(m),
            false => self.l.u.module_class(m),
        });
        if class.is_some_and(|c| self.is_global_scope(c)) {
            return Ok(JsReceiver::GlobalScope);
        }
        let value = match (q, class) {
            (Qualifier::Tree(t), Some(c)) => {
                let pos = self.pos_of(t);
                self.load_module(c, pos)?
            }
            _ => self.gen_qualifier(q)?,
        };
        Ok(JsReceiver::Value(Box::new(value)))
    }
}

/// The value of `receiver`; refuses the global scope (dotty's `ruleOutGlobalScope`).
pub fn rule_out_global_scope(receiver: JsReceiver, at: Span) -> Result<Tree> {
    match receiver {
        JsReceiver::Value(t) => Ok(*t),
        JsReceiver::GlobalScope => unsupported(at, format!("{GLOBAL_SCOPE_AS_VALUE}{GLOBAL_SCOPE_INFO}")),
    }
}

/// Selects `item` of `receiver`, a global reference in the global scope (dotty's
/// `genJSSelectOrGlobalRef`).
pub fn select_or_global_ref(receiver: JsReceiver, item: Tree, at: Span, pos: &Position) -> Result<Tree> {
    let qualifier = match receiver {
        JsReceiver::Value(q) => q,
        JsReceiver::GlobalScope => {
            let reserved = "Invalid selection in the global scope of the reserved identifier name";
            let name = global_ref_name(&item, at, reserved, "Selecting a field of the global scope")?;
            return Ok(Tree::new(TreeKind::JsGlobalRef(name.as_str().into()), pos.clone()));
        }
    };
    Ok(Tree::new(TreeKind::JsSelect { qualifier, item: Box::new(item) }, pos.clone()))
}

/// Calls `method` of `receiver`, a global function in the global scope (dotty's
/// `genJSMethodApplyOrGlobalRefApply`).
pub fn method_apply_or_global_ref_apply(
    receiver: JsReceiver,
    method: Tree,
    args: Vec<TreeOrJsSpread>,
    at: Span,
    pos: &Position,
) -> Result<Tree> {
    let receiver = match receiver {
        JsReceiver::Value(r) => r,
        JsReceiver::GlobalScope => {
            let reserved = "Invalid call in the global scope of the reserved identifier name";
            let name = global_ref_name(&method, at, reserved, "Calling a method of the global scope")?;
            let fun = Box::new(Tree::new(TreeKind::JsGlobalRef(name.as_str().into()), pos.clone()));
            return Ok(Tree::new(TreeKind::JsFunctionApply { fun, args }, pos.clone()));
        }
    };
    let kind = TreeKind::JsMethodApply { receiver, method: Box::new(method), args };
    Ok(Tree::new(kind, pos.clone()))
}

/// The name of global reference `item`, a string literal of a JS identifier; refuses another
/// name with dotty's errors, which start with `reserved` and `selecting`.
fn global_ref_name(item: &Tree, at: Span, reserved: &str, selecting: &str) -> Result<String> {
    let TreeKind::StringLiteral(name) = &item.kind else {
        return unsupported(
            at,
            format!("{selecting} with a dynamic name is not allowed.{GLOBAL_SCOPE_INFO}"),
        );
    };
    let name = name.to_string_lossy();
    if !name.is_ascii() {
        return unsupported(at, "a global reference of a non-ASCII name on Scala.js");
    }
    if is_valid_global_ref_name(&name) {
        return Ok(name);
    }
    match RESERVED_JS_IDENTIFIERS.contains(&name.as_str()) {
        true => unsupported(at, format!("{reserved} `{name}`.{GLOBAL_SCOPE_INFO}")),
        false => unsupported(
            at,
            format!(
                "{selecting} whose name is not a valid JavaScript identifier is not allowed.{GLOBAL_SCOPE_INFO}"
            ),
        ),
    }
}

/// Tells whether a global reference may name `name` (Scala.js's `isValidJSGlobalRefName`): `this`,
/// or an identifier of ASCII letters, digits, `$` and `_` not reserved.
fn is_valid_global_ref_name(name: &str) -> bool {
    let start = |c: char| c.is_ascii_alphabetic() || c == '$' || c == '_';
    let part = |c: char| start(c) || c.is_ascii_digit();
    let identifier = name.chars().next().is_some_and(start) && name.chars().all(part);
    name == "this" || identifier && !RESERVED_JS_IDENTIFIERS.contains(&name)
}
