// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Arguments that are no function literals while overloads are compared, typed against the function
//! type all alternatives agree on there: a method reference is eta-expanded to the parameter types
//! the chosen alternative gives it (dotty's `pretypeArgs`).

use super::named::position_of_arg;
use super::shapes::unblocked_all;
use super::{Member, Resolution};
use crate::ctx::Ctx;
use crate::typer::{Refusal, Typer};
use syntax::ast::{NodeId, Tree};
use tasty::TypeId;

impl Resolution {
    /// Finds the function type argument `i` of `args` is typed against while `alts` are compared:
    /// `tupled_function_pt` for a function with parameter types, for any other argument the type
    /// `(A, B) => ?` if each alternative takes a function of parameters `A`, `B` there, or for the
    /// argument's name. For `nullToNone` in `m.map(nullToNone)` of
    /// `def nullToNone[K, V](t: (K, V))`, where `map` takes `((String, String)) => B` and
    /// `((String, String)) => (K2, V2)`, and also for `if c then nullToNone else identity`.
    pub fn function_arg_pt(
        self,
        t: &mut Typer,
        (args, i): (&[NodeId], usize),
        alts: &[Member],
        ctx: Ctx,
    ) -> Result<Option<TypeId>, Refusal> {
        let (arg, named) = match *t.ast.tree(args[i]) {
            Tree::NamedArg { arg, .. } => (arg, true),
            _ => (args[i], false),
        };
        let unblocked = unblocked_all(t.ast, arg);
        if matches!(t.ast.tree(unblocked), Tree::Function { .. }) {
            return if named { Ok(None) } else { self.tupled_function_pt(t, (arg, i), alts, ctx) };
        }

        let mut positions = alts.iter().map(|&alt| position_of_arg(t, alt, args, i));
        let Some(Some(at)) = positions.next() else { return Ok(None) };
        if !positions.all(|p| p == Some(at)) {
            return Ok(None);
        }
        self.common_formal(t, unblocked, at, alts)
    }
}
