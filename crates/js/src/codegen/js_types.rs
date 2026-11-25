// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/transform/sjs/JSSymUtils.scala
//! The JS types and how their members are called from Scala (dotty's `JSSymUtils`).

use super::{Gen, unsupported};
use lower::{Known, Result};
use names::name_kinds;
use sjsir::{JsBinaryOp, JsUnaryOp};
use syntax::ast::Span;
use tasty::{Kind, SymbolId};

/// The annotation Scala.js puts on the classes and traits extending `js.Any`.
const JS_TYPE_ANNOT: &str = "scala.scalajs.js.annotation.internal.JSType";
/// The annotation of native JS types and members, `@js.native`, a class of the package object.
const JS_NATIVE_ANNOT: &str = "scala.scalajs.js.package$.native";
const JS_GLOBAL_SCOPE_ANNOT: &str = "scala.scalajs.js.annotation.JSGlobalScope";
/// The annotation of the JS name of a member or native JS class, `@JSName`.
pub const JS_NAME_ANNOT: &str = "scala.scalajs.js.annotation.JSName";
const JS_BRACKET_ACCESS_ANNOT: &str = "scala.scalajs.js.annotation.JSBracketAccess";
const JS_BRACKET_CALL_ANNOT: &str = "scala.scalajs.js.annotation.JSBracketCall";
const JS_OPERATOR_ANNOT: &str = "scala.scalajs.js.annotation.JSOperator";

/// The method names that may be JS unary operators (dotty's `JSUnaryOpMethodName`), all of them
/// operators unless named otherwise.
const UNARY_OPS: [(&str, JsUnaryOp); 4] = [
    ("unary_+", JsUnaryOp::Plus),
    ("unary_-", JsUnaryOp::Minus),
    ("unary_~", JsUnaryOp::BitNot),
    ("unary_!", JsUnaryOp::Not),
];

/// The method names that may be JS binary operators (dotty's `JSBinaryOpMethodName`), with
/// whether they are operators unless annotated `@JSOperator`.
const BINARY_OPS: [(&str, JsBinaryOp, bool); 18] = [
    ("+", JsBinaryOp::Add, true),
    ("-", JsBinaryOp::Sub, true),
    ("*", JsBinaryOp::Mul, true),
    ("/", JsBinaryOp::Div, true),
    ("%", JsBinaryOp::Rem, true),
    ("<<", JsBinaryOp::Shl, true),
    (">>", JsBinaryOp::AShr, true),
    (">>>", JsBinaryOp::LShr, true),
    ("|", JsBinaryOp::BitOr, true),
    ("&", JsBinaryOp::BitAnd, true),
    ("^", JsBinaryOp::BitXor, true),
    ("<", JsBinaryOp::Lt, true),
    ("<=", JsBinaryOp::Le, true),
    (">", JsBinaryOp::Gt, true),
    (">=", JsBinaryOp::Ge, true),
    ("&&", JsBinaryOp::And, true),
    ("||", JsBinaryOp::Or, true),
    ("**", JsBinaryOp::Exp, false),
];

/// How a member of a JS type is called (dotty's `JSCallingConvention`).
pub enum Convention {
    /// `f(args)`, of `apply`.
    Call,
    /// `o[key]` and `o[key] = value`.
    BracketAccess,
    /// `o[name](args)`.
    BracketCall,
    Method(String),
    Property(String),
    Unary(JsUnaryOp),
    Binary(JsBinaryOp),
}

impl Gen<'_, '_> {
    /// Tells whether class `c` is a JS type (dotty's `isJSType`): annotated `@JSType`, as
    /// Scala.js marks the classes and traits extending `js.Any`, or extending `js.Any`, which
    /// `PrepJSInterop` marks.
    pub fn is_js_type(&mut self, c: SymbolId) -> bool {
        if let Some(&known) = self.js_types.get(&c) {
            return known;
        }
        let is = self.l.u.is_class(c)
            && (self.l.u.is_annotated(c, JS_TYPE_ANNOT)
                || self.l.u.linearization(c).iter().any(|&b| self.l.is_known(b, Known::JsAny)));
        self.js_types.insert(c, is);
        is
    }

    /// Tells whether the class of binary name `binary` is a JS type.
    pub fn is_js_type_named(&mut self, binary: &str) -> bool {
        if self.unit_js_classes.contains(binary) {
            return true;
        }
        match self.l.u.class_of_binary_name(binary) {
            Some(c) => self.is_js_type(c),
            None => false,
        }
    }

    /// Tells whether `s` is annotated `@js.native`.
    pub fn is_native_js(&mut self, s: SymbolId) -> bool {
        self.l.u.is_annotated(s, JS_NATIVE_ANNOT)
    }

    /// Tells whether object class `c` stands for the global scope (`@JSGlobalScope`).
    pub fn is_global_scope(&mut self, c: SymbolId) -> bool {
        self.l.u.is_annotated(c, JS_GLOBAL_SCOPE_ANNOT)
    }

    /// Determines how member `m` of a JS type is called (dotty's `JSCallingConvention.of`):
    /// `@JSBracketAccess`, `@JSBracketCall`, `apply` as a call, an operator by its name, a
    /// property (a value, a method without parameter lists, a setter) or a method, by its
    /// `@JSName` or its name; the field of a JS class's value a property of the class's JS name.
    /// Refuses a `@JSName` this reader has no literal of (of a Scala 2 library, or computed).
    pub fn convention(&mut self, m: SymbolId, at: Span) -> Result<Convention> {
        if self.l.u.is_annotated(m, JS_BRACKET_ACCESS_ANNOT) {
            return Ok(Convention::BracketAccess);
        }
        if self.l.u.is_annotated(m, JS_BRACKET_CALL_ANNOT) {
            return Ok(Convention::BracketCall);
        }
        let name = self.l.u.symbol(m).name.clone();
        if self.l.js_class_fields.contains_key(&m) {
            let js_name = self.js_name(m, at)?;
            return Ok(Convention::Property(js_name));
        }
        if self.l.u.is_annotated(m, JS_NAME_ANNOT) {
            let Some(js_name) = self.l.u.annotation_literal(m, JS_NAME_ANNOT) else {
                return unsupported(
                    at,
                    format!("a call of `{name}`, whose @JSName is not a literal of this run"),
                );
            };
            return Ok(self.property_or_method(m, js_name));
        }
        let params = self.param_count(m);
        let operator = self.l.u.is_annotated(m, JS_OPERATOR_ANNOT);
        if name == names::nme::APPLY {
            return Ok(Convention::Call);
        }
        if let Some(&(_, op)) = UNARY_OPS.iter().find(|(n, _)| *n == name)
            && params == 0
        {
            return Ok(Convention::Unary(op));
        }
        if let Some(&(_, op, default)) = BINARY_OPS.iter().find(|(n, ..)| *n == name)
            && (default || operator)
            && params == 1
        {
            return Ok(Convention::Binary(op));
        }
        let js_name = name.strip_suffix(name_kinds::SETTER_SUFFIX).unwrap_or(&name).to_owned();
        Ok(self.property_or_method(m, js_name))
    }

    /// Tells whether `m` is a JS getter or setter (dotty's `isJSProperty`).
    pub fn is_js_property(&mut self, m: SymbolId) -> bool {
        matches!(self.property_or_method(m, String::new()), Convention::Property(_))
    }

    /// A property of `m` named `js_name` if `m` is a getter or setter (dotty's `isJSProperty`),
    /// else a method.
    fn property_or_method(&mut self, m: SymbolId, js_name: String) -> Convention {
        let sym = self.l.u.symbol(m);
        let setter = sym.kind == Kind::Def && sym.name.ends_with(name_kinds::SETTER_SUFFIX);
        let getter = self.l.u.is_module(m) || sym.kind != Kind::Def || self.is_parameterless(m);
        match getter || setter {
            true => Convention::Property(js_name),
            false => Convention::Method(js_name),
        }
    }

    /// Tells whether method `m` has no parameter lists, not even an empty one.
    pub fn is_parameterless(&mut self, m: SymbolId) -> bool {
        let mut info = self.l.u.info(m);
        if let Some(p) = self.l.u.poly(info) {
            info = p.result;
        }
        self.l.u.method(info).is_none()
    }

    /// Counts the value parameters of method `m` in all its lists.
    fn param_count(&mut self, m: SymbolId) -> usize {
        let mut info = self.l.u.info(m);
        let mut n = 0;
        loop {
            if let Some(p) = self.l.u.poly(info) {
                info = p.result;
            }
            let Some(method) = self.l.u.method(info) else { return n };
            n += method.param_types().len();
            info = method.result;
        }
    }
}
