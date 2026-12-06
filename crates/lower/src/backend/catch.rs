// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/backend/jvm/BCodeSyncAndTry.scala
//   compiler/src/dotty/tools/backend/sjs/JSCodeGen.scala
// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); translated to Rust and changed:
//   nscplugin/src/main/scala-3/scala/scalanative/nscplugin/NirGenExpr.scala

use crate::Lower;
use crate::phases::literals::is_wildcard;
use tasty::{SymbolId, TypeId};
use typer::tpd::{TNodeId, Tree};

/// What a catch case catches.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Caught {
    /// Every exception: `case _`.
    Any,
    /// The exceptions of a type: `case _: E`, `case e: E`, `case e @ _`.
    Of(TypeId),
}

/// A catch case as the code generators emit it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CatchCase {
    /// The exceptions it catches.
    pub caught: Caught,
    /// The symbol it binds the exception to.
    pub bound: Option<SymbolId>,
    /// Its body.
    pub body: TNodeId,
}

/// A case of a `try` the code generators do not support.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotCatchCase {
    /// A case with a guard.
    Guard,
    /// A pattern other than `_`, `_: E` or a binding of either.
    Pattern,
}

impl NotCatchCase {
    /// Names the unsupported case, as a refusal says it.
    pub fn what(self) -> &'static str {
        match self {
            NotCatchCase::Guard => "a catch case with a guard",
            NotCatchCase::Pattern => "a catch pattern other than a type test",
        }
    }
}

/// Reads catch case `c` of a `try` (the cases dotty's backends emit after `TryCatchPatterns`,
/// which moves every other case into a match of the last one): `case _: E` catches `E`, `case _`
/// everything, and `case e: E` and `case e @ _` the type of `e`, which they bind.
///
/// Refuses a case with a guard and any other pattern, e.g. `case e @ Some(_)`.
pub fn catch_case(l: &mut Lower, c: TNodeId) -> Result<CatchCase, NotCatchCase> {
    let Tree::CaseDef { pat, guard: None, body } = *l.tpd.tree(c) else {
        return Err(NotCatchCase::Guard);
    };
    let (caught, bound) = match *l.tpd.tree(pat) {
        Tree::Typed { expr, tpt } if is_wildcard(l, expr) => (Caught::Of(l.tpd.tpe(tpt)), None),
        _ if is_wildcard(l, pat) => (Caught::Any, None),
        Tree::Bind { body: inner, .. } if is_type_test(l, inner) => {
            let sym = l.tpd.sym(pat).expect("a bound symbol");
            (Caught::Of(l.u.info(sym)), Some(sym))
        }
        _ => return Err(NotCatchCase::Pattern),
    };
    Ok(CatchCase { caught, bound, body })
}

/// Tells whether pattern `p` is `_` or `_: E`.
fn is_type_test(l: &Lower, p: TNodeId) -> bool {
    match *l.tpd.tree(p) {
        Tree::Typed { expr, .. } => is_wildcard(l, expr),
        _ => is_wildcard(l, p),
    }
}
