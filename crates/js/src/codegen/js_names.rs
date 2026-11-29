// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/JSSymUtils.scala
//! The JS names of members (dotty's `JSName`, `jsName`, `genExpr(JSName)`).

use super::js_types::JS_NAME_ANNOT;
use super::{Gen, unsupported};
use lower::Result;
use sjsir::{Position, Tree, TreeKind, Utf16String};
use syntax::ast::Span;
use tasty::SymbolId;

/// The JS name of a member (dotty's `JSName`).
#[derive(Clone, Debug, PartialEq)]
pub enum JsName {
    /// A string, of `@JSName("name")` or the member's name.
    Literal(String),
    /// The value of a static `js.Symbol` val, by its getter, of `@JSName(Names.sym)`.
    Computed(SymbolId),
}

impl Gen<'_, '_> {
    /// Determines the JS name of `sym` (dotty's `jsName`): its `@JSName`, else its name; of the
    /// field of a JS class's value, the class's. Refuses a `@JSName` this run has neither a
    /// literal nor a `js.Symbol` of (of a Scala 2 library, or computed).
    pub fn js_name(&mut self, sym: SymbolId, span: Span) -> Result<JsName> {
        if let Some(&class) = self.l.js_class_fields.get(&sym) {
            return self.js_name(class, span);
        }
        if !self.l.u.is_annotated(sym, JS_NAME_ANNOT) {
            return Ok(JsName::Literal(default_js_name(&self.l.u.symbol(sym).name)));
        }
        if let Some(&symbol) = self.l.js_name_symbols.get(&sym) {
            return Ok(JsName::Computed(symbol));
        }
        match self.l.u.annotation_literal(sym, JS_NAME_ANNOT) {
            Some(name) => Ok(JsName::Literal(name)),
            None => unsupported(span, "a @JSName that is not a literal or js.Symbol of this run"),
        }
    }

    /// Determines the JS name of `sym` as `js_name` does; refuses a `js.Symbol`.
    pub fn literal_js_name(&mut self, sym: SymbolId, span: Span) -> Result<String> {
        match self.js_name(sym, span)? {
            JsName::Literal(name) => Ok(name),
            JsName::Computed(_) => unsupported(span, "a native JS class or object named by a js.Symbol"),
        }
    }

    /// Builds the tree of JS name `name` (dotty's `genExpr(JSName)`, `genComputedJSName`): a
    /// string, or the call of the getter of a `js.Symbol` on its object. Refuses the getter of a
    /// JS object.
    pub fn js_name_tree(&mut self, name: &JsName, pos: &Position) -> Result<Tree> {
        let symbol = match name {
            JsName::Literal(name) => {
                return Ok(Tree::new(TreeKind::StringLiteral(Utf16String::from(name.as_str())), pos.clone()));
            }
            JsName::Computed(symbol) => *symbol,
        };
        let owner = self.l.u.symbol(symbol).owner.expect("a js.Symbol's object");
        if self.is_js_type(owner) {
            return unsupported(Span::NONE, "a @JSName of a js.Symbol defined in a JS object");
        }
        let module = self.load_module(owner, pos.clone())?;
        self.apply_method(module, symbol, Vec::new(), pos)
    }

    /// Writes JS name `name` as dotty's `displayName`: the string, or the getter's full name.
    pub fn display_js_name(&self, name: &JsName) -> String {
        match name {
            JsName::Literal(name) => name.clone(),
            JsName::Computed(getter) => self.l.u.full_name(*getter),
        }
    }

    /// Writes JS name `name` as dotty's errors show it: `Literal(name)`, `Computed(method sym)`.
    pub fn shown_js_name(&self, name: &JsName) -> String {
        match name {
            JsName::Literal(name) => format!("Literal({name})"),
            JsName::Computed(getter) => format!("Computed(method {})", self.l.u.symbol(*getter).name),
        }
    }
}

/// The JS name of a class or object named `name` (dotty's `defaultJSName`): without the `$` of an
/// object's class.
pub fn default_js_name(name: &str) -> String {
    name.strip_suffix('$').unwrap_or(name).to_owned()
}
