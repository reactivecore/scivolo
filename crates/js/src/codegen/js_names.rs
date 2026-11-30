// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//   compiler/src/dotty/tools/dotc/transform/sjs/JSSymUtils.scala
//! The JS names of members (dotty's `JSName`, `jsName`, `genExpr(JSName)`).

use super::js_calls::JsCall;
use super::js_globals::JsReceiver;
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
    /// field of a JS class's value, the class's; of a setter, its getter's; of an object, its
    /// class's. Refuses a `@JSName` whose argument is neither a
    /// string constant nor a path to a `js.Symbol` in TASTy, a pickle or this run.
    pub fn js_name(&mut self, sym: SymbolId, span: Span) -> Result<JsName> {
        if let Some(&class) = self.l.js_class_fields.get(&sym) {
            return self.js_name(class, span);
        }
        if !self.l.u.is_annotated(sym, JS_NAME_ANNOT) {
            return Ok(JsName::Literal(default_js_name(&self.l.u.symbol(sym).name)));
        }
        let getter = self.getter_of_setter(sym);
        let module_class = self.l.u.is_module(sym).then(|| self.l.u.module_class(sym)).flatten();
        for s in std::iter::once(sym).chain(getter).chain(module_class) {
            if let Some(&symbol) = self.l.js_name_symbols.get(&s) {
                return Ok(JsName::Computed(symbol));
            }
            if let Some(name) = self.l.js_name_strings.get(&s) {
                return Ok(JsName::Literal(name.clone()));
            }
        }
        if let Some(name) = self.l.u.annotation_literal(sym, JS_NAME_ANNOT) {
            return Ok(JsName::Literal(name));
        }
        let path = self.l.u.annotation_path_arg(sym, JS_NAME_ANNOT);
        match path.filter(|&s| !self.is_string_valued(s)) {
            Some(symbol) => Ok(JsName::Computed(symbol)),
            None => unsupported(span, "a @JSName that is neither a string constant nor a js.Symbol path"),
        }
    }

    /// Finds the getter of setter `s`, `x` of `x_=`, which carries the `@JSName` of their `var`.
    fn getter_of_setter(&mut self, s: SymbolId) -> Option<SymbolId> {
        let name = self.l.u.symbol(s).name.strip_suffix(names::name_kinds::SETTER_SUFFIX)?.to_owned();
        let owner = self.l.u.symbol(s).owner?;
        let getters = self.l.u.decls_named(owner, name.as_str());
        getters.into_iter().find(|&g| self.l.u.symbol(g).kind.is_term())
    }

    /// Tells whether value or getter `s` gives a `String`.
    fn is_string_valued(&mut self, s: SymbolId) -> bool {
        let info = self.l.u.info(s);
        let result = self.l.u.method(info).map_or(info, |m| m.result);
        let string = self.l.u.class_ref(tasty::defn::STRING);
        self.l.u.is_subtype(result, string)
    }

    /// Determines the JS name of `sym` as `js_name` does; refuses a `js.Symbol`.
    pub fn literal_js_name(&mut self, sym: SymbolId, span: Span) -> Result<String> {
        match self.js_name(sym, span)? {
            JsName::Literal(name) => Ok(name),
            JsName::Computed(_) => unsupported(span, "a native JS class or object named by a js.Symbol"),
        }
    }

    /// Builds the tree of JS name `name` (dotty's `genExpr(JSName)`, `genComputedJSName`): a
    /// string, or the call of the getter of a `js.Symbol` on its object, a JS call of a JS object's.
    /// Refuses a `js.Symbol` that is no member of its object.
    pub fn js_name_tree(&mut self, name: &JsName, pos: &Position) -> Result<Tree> {
        let symbol = match name {
            JsName::Literal(name) => {
                return Ok(Tree::new(TreeKind::StringLiteral(Utf16String::from(name.as_str())), pos.clone()));
            }
            JsName::Computed(symbol) => *symbol,
        };
        let owner = self.l.u.symbol(symbol).owner.expect("a js.Symbol's object");
        if !self.l.u.is_module_class(owner) && !self.l.u.is_module(owner) {
            return unsupported(Span::NONE, "a @JSName of a js.Symbol local to an object's constructor");
        }
        if self.is_js_type(owner) {
            return self.gen_js_object_member(symbol, owner, pos);
        }
        let module = self.load_module(owner, pos.clone())?;
        self.apply_method(module, symbol, Vec::new(), pos)
    }

    /// Calls `js.Symbol` getter `getter` of JS object class `owner` (dotty's JS cases of
    /// `genComputedJSName`) as its calling convention says. Refuses a private member of a
    /// non-native object.
    fn gen_js_object_member(&mut self, getter: SymbolId, owner: SymbolId, pos: &Position) -> Result<Tree> {
        if self.is_non_native_js_class(owner) && !self.is_js_exposed(getter) {
            return unsupported(Span::NONE, "a @JSName of a private js.Symbol of a JS object");
        }

        let receiver = match self.is_global_scope(owner) {
            true => JsReceiver::GlobalScope,
            false => JsReceiver::Value(Box::new(self.load_module(owner, pos.clone())?)),
        };
        let call = JsCall { at: Span::NONE, pos: pos.clone(), member: getter, receiver, args: Vec::new() };
        self.gen_js_call(call, false)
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
