// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
//! The classes lambdas implement, which decide what closures they become (dotty's `genClosure`).

use super::{Gen, unsupported};
use lower::{Known, Result};
use typer::tpd::TNodeId;

/// The prefix of the function classes `scala.FunctionN`.
const FUNCTION: &str = "scala.Function";

/// What a lambda implements.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LambdaKind {
    /// `scala.FunctionN`.
    Function,
    Xxl,
    /// A JS function type, an arrow function.
    Js,
    /// A `js.ThisFunction`, a function whose first parameter is its `this`.
    ThisFunction,
}

impl Gen<'_, '_> {
    /// Classifies closure `t` of type tree `tpt` by the class it implements; a closure without
    /// type tree implements the `FunctionN` of its arity. Refuses other Scala classes and a JS
    /// function type whose method has a repeated parameter.
    pub fn lambda_kind(&mut self, t: TNodeId, tpt: Option<TNodeId>) -> Result<LambdaKind> {
        let Some(tpt) = tpt else { return Ok(LambdaKind::Function) };
        let tpe = self.l.tpd.tpe(tpt);
        let class = self.l.u.class_symbol(tpe);
        let at = self.l.tpd.span(t);
        if let Some(c) = class.filter(|&c| self.is_js_type(c)) {
            let sam = lower::abstract_methods(self.l, c);
            if sam.into_iter().any(|m| self.repeated_params(m).contains(&true)) {
                return unsupported(at, "a JS function lambda with a repeated parameter on Scala.js");
            }
            let this_function =
                self.l.u.linearization(c).iter().any(|&b| self.l.is_known(b, Known::JsThisFunction));
            return Ok(if this_function { LambdaKind::ThisFunction } else { LambdaKind::Js });
        }
        match class.map(|c| self.l.u.full_name(c)).as_deref() {
            Some(tasty::defn::FUNCTION_XXL) => Ok(LambdaKind::Xxl),
            Some(c) if c.strip_prefix(FUNCTION).is_some_and(|n| n.parse::<usize>().is_ok()) => {
                Ok(LambdaKind::Function)
            }
            _ => unsupported(at, "a lambda of a class other than FunctionN on Scala.js"),
        }
    }
}
