// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! Calls of members of JS types (dotty's `genApplyJSMethodGeneric`, `genExprOrGlobalScope`,
//! `genJSSelectOrGlobalRef`, `genJSMethodApplyOrGlobalRefApply`).

use super::js_types::Convention;
use super::refs::Qualifier;
use super::{Gen, unsupported};
use lower::{Known, Result};
use sjsir::{Position, Tree, TreeKind, TreeOrJsSpread, Utf16String};
use syntax::ast::Span;
use tasty::{Erased, SymbolId};
use typer::tpd::Tree as T;

/// The sentence dotty ends its errors on the global scope with.
const GLOBAL_SCOPE_INFO: &str =
    "\n  See https://www.scala-js.org/doc/interoperability/global-scope.html for further information.";
/// dotty's error on the global scope used as a value.
pub const GLOBAL_SCOPE_AS_VALUE: &str =
    "Loading the global scope as a value (anywhere but as the left-hand-side of a `.`-selection) is not allowed.";

/// The method of JS functions calling them with an explicit `this`.
const THIS_FUNCTION_CALL: &str = "call";

/// The identifiers no reference of the global scope may name, but `this` (Scala.js's
/// `JSGlobalRef.ReservedJSIdentifierNames`).
const RESERVED_JS_IDENTIFIERS: [&str; 46] = [
    "arguments", "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete",
    "do", "else", "enum", "export", "extends", "false", "finally", "for", "function", "if", "implements",
    "import", "in", "instanceof", "interface", "let", "new", "null", "package", "private", "protected",
    "public", "return", "static", "super", "switch", "this", "throw", "true", "try", "typeof", "var",
    "void", "while", "with", "yield",
];

/// The receiver of a call of a JS member: a value, or the global scope (dotty's
/// `MaybeGlobalScope`).
pub enum JsReceiver {
    Value(Tree),
    GlobalScope,
}

/// A call of a JS member: where it is, the member, its receiver and its arguments.
pub struct JsCall {
    pub at: Span,
    pub pos: Position,
    pub member: SymbolId,
    pub receiver: JsReceiver,
    pub args: Vec<TreeOrJsSpread>,
}

impl Gen<'_, '_> {
    /// Generates qualifier `q` of a JS member, the global scope for an object annotated
    /// `@JSGlobalScope` (dotty's `genExprOrGlobalScope`).
    pub fn gen_receiver(&mut self, q: Qualifier) -> Result<JsReceiver> {
        let module = match q {
            Qualifier::Tree(t) => match *self.l.tpd.tree(t) {
                T::Select { .. } | T::Ident { .. } => self.l.tpd.sym(t).filter(|&s| self.l.u.is_module(s)),
                T::This { .. } => self.l.tpd.sym(t).filter(|&c| self.l.u.is_module_class(c) && Some(c) != self.class),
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
        Ok(JsReceiver::Value(self.gen_qualifier(q)?))
    }

    /// Generates call `c` of a member of a JS type as its calling convention says (dotty's
    /// `genApplyJSMethodGeneric`), its result unboxed to the member's type in an expression.
    /// Refuses what dotty rejects: the global scope as a value, a selection of it by a name
    /// other than an identifier's.
    pub fn gen_js_call(&mut self, c: JsCall, stat: bool) -> Result<Tree> {
        let JsCall { at, pos, member, receiver, mut args } = c;
        let tree = |kind| Tree::new(kind, pos.clone());
        let boxed = match self.convention(member, at)? {
            Convention::Unary(op) => {
                tree(TreeKind::JsUnaryOp { op, lhs: Box::new(rule_out_global_scope(receiver, at)?) })
            }
            Convention::Binary(op) => {
                let lhs = Box::new(rule_out_global_scope(receiver, at)?);
                tree(TreeKind::JsBinaryOp { op, lhs, rhs: Box::new(no_spread(args.remove(0), at)?) })
            }
            Convention::Call => {
                let fun = Box::new(rule_out_global_scope(receiver, at)?);
                let owner = self.l.u.symbol(member).owner.expect("a member's class");
                let this_function = self.l.u.linearization(owner).iter().any(|&b| self.l.is_known(b, Known::JsThisFunction));
                match this_function {
                    true => {
                        let method = Box::new(string(THIS_FUNCTION_CALL, &pos));
                        tree(TreeKind::JsMethodApply { receiver: fun, method, args })
                    }
                    false => tree(TreeKind::JsFunctionApply { fun, args }),
                }
            }
            Convention::Property(name) => {
                let item = string(&name, &pos);
                self.select_or_assign(receiver, item, args, (at, &pos))?
            }
            Convention::BracketAccess => {
                let key = no_spread(args.remove(0), at)?;
                self.select_or_assign(receiver, key, args, (at, &pos))?
            }
            Convention::BracketCall => {
                let method = no_spread(args.remove(0), at)?;
                method_apply_or_global_ref_apply(receiver, method, args, (at, &pos))?
            }
            Convention::Method(name) => {
                method_apply_or_global_ref_apply(receiver, string(&name, &pos), args, (at, &pos))?
            }
        };
        if stat {
            return Ok(boxed);
        }
        let result = self.l.u.erased_method(member).1;
        let getter = self.l.u.symbol(member).kind != tasty::Kind::Def;
        match result {
            Erased::Class(c) if c == tasty::defn::BOXED_UNIT && getter => {
                Ok(Tree::block(vec![boxed, tree(TreeKind::Undefined)], pos.clone()))
            }
            result => self.js_unbox(boxed, &result, at, pos),
        }
    }

    /// Selects `item` of `receiver`, or assigns the only one of `args` to it.
    fn select_or_assign(
        &mut self,
        receiver: JsReceiver,
        item: Tree,
        args: Vec<TreeOrJsSpread>,
        (at, pos): (Span, &Position),
    ) -> Result<Tree> {
        let lhs = select_or_global_ref(receiver, item, (at, pos))?;
        let mut args = args.into_iter();
        match (args.next(), args.next()) {
            (None, _) => Ok(lhs),
            (Some(value), None) => {
                let rhs = Box::new(no_spread(value, at)?);
                Ok(Tree::new(TreeKind::Assign { lhs: Box::new(lhs), rhs }, pos.clone()))
            }
            _ => unsupported(at, "a JS property access of more than one argument"),
        }
    }

    /// Unboxes `value`, a JS value, to erased type `to` (dotty's `unbox`); refuses a value class.
    pub fn js_unbox(&mut self, value: Tree, to: &Erased, at: Span, pos: Position) -> Result<Tree> {
        match to {
            Erased::Unit => Ok(value),
            Erased::Value(..) => unsupported(at, "a value class from JS on Scala.js"),
            to => {
                let tpe = self.ir_type(to)?;
                match to {
                    Erased::Prim(_) => Ok(Tree::new(TreeKind::AsInstanceOf { expr: Box::new(value), tpe }, pos)),
                    _ => self.as_instance_of(value, &tpe, pos),
                }
            }
        }
    }
}

/// The value of `receiver`; refuses the global scope (dotty's `ruleOutGlobalScope`).
pub fn rule_out_global_scope(receiver: JsReceiver, at: Span) -> Result<Tree> {
    match receiver {
        JsReceiver::Value(t) => Ok(t),
        JsReceiver::GlobalScope => unsupported(at, format!("{GLOBAL_SCOPE_AS_VALUE}{GLOBAL_SCOPE_INFO}")),
    }
}

/// Selects `item` of `receiver`, a global reference in the global scope (dotty's
/// `genJSSelectOrGlobalRef`).
fn select_or_global_ref(receiver: JsReceiver, item: Tree, (at, pos): (Span, &Position)) -> Result<Tree> {
    let qualifier = match receiver {
        JsReceiver::Value(q) => q,
        JsReceiver::GlobalScope => {
            let name = global_ref_name(&item, at, "Invalid selection in the global scope of the reserved identifier name", "Selecting a field of the global scope")?;
            return Ok(Tree::new(TreeKind::JsGlobalRef(name.as_str().into()), pos.clone()));
        }
    };
    Ok(Tree::new(TreeKind::JsSelect { qualifier: Box::new(qualifier), item: Box::new(item) }, pos.clone()))
}

/// Calls `method` of `receiver`, a global function in the global scope (dotty's
/// `genJSMethodApplyOrGlobalRefApply`).
fn method_apply_or_global_ref_apply(
    receiver: JsReceiver,
    method: Tree,
    args: Vec<TreeOrJsSpread>,
    (at, pos): (Span, &Position),
) -> Result<Tree> {
    let receiver = match receiver {
        JsReceiver::Value(r) => r,
        JsReceiver::GlobalScope => {
            let name = global_ref_name(&method, at, "Invalid call in the global scope of the reserved identifier name", "Calling a method of the global scope")?;
            let fun = Box::new(Tree::new(TreeKind::JsGlobalRef(name.as_str().into()), pos.clone()));
            return Ok(Tree::new(TreeKind::JsFunctionApply { fun, args }, pos.clone()));
        }
    };
    let kind = TreeKind::JsMethodApply { receiver: Box::new(receiver), method: Box::new(method), args };
    Ok(Tree::new(kind, pos.clone()))
}

/// The name of global reference `item`, a string literal of a JS identifier; refuses another
/// name with dotty's errors, which start with `reserved` and `selecting`.
fn global_ref_name(item: &Tree, at: Span, reserved: &str, selecting: &str) -> Result<String> {
    let TreeKind::StringLiteral(name) = &item.kind else {
        return unsupported(at, format!("{selecting} with a dynamic name is not allowed.{GLOBAL_SCOPE_INFO}"));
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
            format!("{selecting} whose name is not a valid JavaScript identifier is not allowed.{GLOBAL_SCOPE_INFO}"),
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

/// The tree of argument `arg`; refuses a spread (dotty asserts none).
fn no_spread(arg: TreeOrJsSpread, at: Span) -> Result<Tree> {
    match arg {
        TreeOrJsSpread::Tree(t) => Ok(t),
        TreeOrJsSpread::Spread { .. } => unsupported(at, "a spread argument of a JS operator or property"),
    }
}

/// Builds string literal `s` at `pos`.
pub fn string(s: &str, pos: &Position) -> Tree {
    Tree::new(TreeKind::StringLiteral(Utf16String::from(s)), pos.clone())
}
