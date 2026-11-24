// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! JS objects and the global scope (dotty's `genLoadModuleOrGlobalScope`, `genExprOrGlobalScope`,
//! `ruleOutGlobalScope`, `genJSSelectOrGlobalRef`, `genJSMethodApplyOrGlobalRefApply`).

use super::refs::Qualifier;
use super::{Gen, unsupported};
use lower::{RESERVED_JS_IDENTIFIERS, Result, is_valid_js_global_ref_name};
use sjsir::{Position, Tree, TreeKind, TreeOrJsSpread};
use syntax::ast::Span;
use tasty::SymbolId;
use typer::tpd::Tree as T;

/// The sentence dotty ends its errors on the global scope with.
const GLOBAL_SCOPE_INFO: &str =
    "\n  See https://www.scala-js.org/doc/interoperability/global-scope.html for further information.";
/// dotty's error on the global scope used as a value.
const GLOBAL_SCOPE_AS_VALUE: &str = "Loading the global scope as a value (anywhere but as the left-hand-side of a `.`-selection) is not allowed.";
/// The global dotty refers to after an error on a global reference.
const ERRONEOUS: &str = "erroneous";
/// dotty's error on a super call of a JS operator or function call.
const ILLEGAL_SUPER_CALL: &str = "Illegal super call in Scala.js-defined JS class";

/// The receiver of a call of a JS member: a value, the global scope (dotty's
/// `MaybeGlobalScope`), or `this` through the constructor of the JS super class (dotty's
/// `jsSuperClassValue`).
pub enum JsReceiver {
    Value(Box<Tree>),
    GlobalScope,
    Super { super_class: Box<Tree>, receiver: Box<Tree> },
}

/// What a reference in the global scope does, for dotty's errors.
#[derive(Clone, Copy)]
enum GlobalUse {
    Select,
    Call,
}

impl Gen<'_, '_> {
    /// Loads JS object class `c` (dotty's `genLoadModuleOrGlobalScope` of a JS type); the
    /// global scope is an error.
    pub fn load_js_module(&mut self, c: SymbolId, at: Span, pos: Position) -> Result<Tree> {
        if self.is_global_scope(c) {
            return Ok(self.rule_out_global_scope(JsReceiver::GlobalScope, at, &pos));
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

    /// The value of `receiver`; the global scope is an error (dotty's `ruleOutGlobalScope`).
    pub fn rule_out_global_scope(&mut self, receiver: JsReceiver, at: Span, pos: &Position) -> Tree {
        match receiver {
            JsReceiver::Value(t) => *t,
            JsReceiver::GlobalScope => {
                self.l.report_error(at, format!("{GLOBAL_SCOPE_AS_VALUE}{GLOBAL_SCOPE_INFO}"));
                Tree::new(TreeKind::Undefined, pos.clone())
            }
            JsReceiver::Super { receiver, .. } => {
                self.l.report_error(at, ILLEGAL_SUPER_CALL);
                *receiver
            }
        }
    }

    /// Selects `item` of `receiver`, a global reference in the global scope (dotty's
    /// `genJSSelectOrGlobalRef`).
    pub fn select_or_global_ref(
        &mut self,
        receiver: JsReceiver,
        item: Tree,
        at: Span,
        pos: &Position,
    ) -> Result<Tree> {
        let qualifier = match receiver {
            JsReceiver::Value(q) => q,
            JsReceiver::GlobalScope => {
                let name = self
                    .global_ref_name(&item, GlobalUse::Select, at)?
                    .unwrap_or_else(|| ERRONEOUS.to_owned());
                return Ok(Tree::new(TreeKind::JsGlobalRef(name.as_str().into()), pos.clone()));
            }
            JsReceiver::Super { super_class, receiver } => {
                let kind = TreeKind::JsSuperSelect { super_class, receiver, item: Box::new(item) };
                return Ok(Tree::new(kind, pos.clone()));
            }
        };
        Ok(Tree::new(TreeKind::JsSelect { qualifier, item: Box::new(item) }, pos.clone()))
    }

    /// Calls `method` of `receiver`, a global function in the global scope (dotty's
    /// `genJSMethodApplyOrGlobalRefApply`).
    pub fn method_apply_or_global_ref_apply(
        &mut self,
        receiver: JsReceiver,
        method: Tree,
        args: Vec<TreeOrJsSpread>,
        (at, pos): (Span, &Position),
    ) -> Result<Tree> {
        let receiver = match receiver {
            JsReceiver::Value(r) => r,
            JsReceiver::GlobalScope => {
                let Some(name) = self.global_ref_name(&method, GlobalUse::Call, at)? else {
                    return Ok(Tree::new(TreeKind::Undefined, pos.clone()));
                };
                let fun = Box::new(Tree::new(TreeKind::JsGlobalRef(name.as_str().into()), pos.clone()));
                return Ok(Tree::new(TreeKind::JsFunctionApply { fun, args }, pos.clone()));
            }
            JsReceiver::Super { super_class, receiver } => {
                let kind =
                    TreeKind::JsSuperMethodCall { super_class, receiver, method: Box::new(method), args };
                return Ok(Tree::new(kind, pos.clone()));
            }
        };
        let kind = TreeKind::JsMethodApply { receiver, method: Box::new(method), args };
        Ok(Tree::new(kind, pos.clone()))
    }

    /// The name of global reference `item`, a string literal of a JS identifier; another name is
    /// one of dotty's errors and gives `None`. Refuses a name of other than ASCII characters.
    fn global_ref_name(&mut self, item: &Tree, what: GlobalUse, at: Span) -> Result<Option<String>> {
        let (reserved, doing) = match what {
            GlobalUse::Select => ("selection", "Selecting a field"),
            GlobalUse::Call => ("call", "Calling a method"),
        };
        let TreeKind::StringLiteral(name) = &item.kind else {
            let message =
                format!("{doing} of the global scope with a dynamic name is not allowed.{GLOBAL_SCOPE_INFO}");
            self.l.report_error(at, message);
            return Ok(None);
        };
        let name = name.to_string_lossy();
        if !name.is_ascii() {
            return unsupported(at, "a global reference of a non-ASCII name on Scala.js");
        }
        if is_valid_js_global_ref_name(&name) {
            return Ok(Some(name));
        }
        let message = match RESERVED_JS_IDENTIFIERS.contains(&name.as_str()) {
            true => {
                format!("Invalid {reserved} in the global scope of the reserved identifier name `{name}`.")
            }
            false => format!(
                "{doing} of the global scope whose name is not a valid JavaScript identifier is not allowed."
            ),
        };
        self.l.report_error(at, format!("{message}{GLOBAL_SCOPE_INFO}"));
        Ok(None)
    }
}
