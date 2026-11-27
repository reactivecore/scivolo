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
    /// A JS function type, an arrow function; `repeated` if its method's last parameter is.
    Js {
        repeated: bool,
    },
    /// A `js.ThisFunction`, a function whose first parameter is its `this`.
    ThisFunction {
        repeated: bool,
    },
}

impl LambdaKind {
    /// Tells whether the lambda's last parameter is the rest parameter of a JS function.
    pub fn repeated(self) -> bool {
        matches!(self, Self::Js { repeated: true } | Self::ThisFunction { repeated: true })
    }
}

impl Gen<'_, '_> {
    /// Classifies closure `t` of type tree `tpt` by the class it implements; a closure without
    /// type tree implements the `FunctionN` of its arity. Refuses other Scala classes.
    pub fn lambda_kind(&mut self, t: TNodeId, tpt: Option<TNodeId>) -> Result<LambdaKind> {
        let Some(tpt) = tpt else { return Ok(LambdaKind::Function) };
        let tpe = self.l.tpd.tpe(tpt);
        let class = self.l.u.class_symbol(tpe);
        let at = self.l.tpd.span(t);
        if let Some(c) = class.filter(|&c| self.is_js_type(c)) {
            let sam = lower::abstract_methods(self.l, c);
            let repeated = sam.into_iter().any(|m| self.repeated_params(m).contains(&true));
            let this_function =
                self.l.u.linearization(c).iter().any(|&b| self.l.is_known(b, Known::JsThisFunction));
            return Ok(match this_function {
                true => LambdaKind::ThisFunction { repeated },
                false => LambdaKind::Js { repeated },
            });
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
