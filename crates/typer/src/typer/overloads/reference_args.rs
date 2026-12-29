// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Arguments that are references while overloads are compared, typed against the function type
//! all alternatives agree on there: a method reference is eta-expanded to the parameter types
//! the chosen alternative gives it (dotty's `typedArg` adapting the unadapted reference).

use super::shapes::unblocked_all;
use super::{Member, Resolution};
use crate::ctx::Ctx;
use crate::typer::{Refusal, Typer};
use syntax::ast::{NodeId, Tree};
use tasty::TypeId;

impl Resolution {
    /// Finds the function type argument `arg` at position `i` is typed against while `alts` are
    /// compared: `tupled_function_pt` for a function with parameter types, `reference_pt` for a
    /// reference; `None` for other arguments.
    pub fn function_arg_pt(
        self,
        t: &mut Typer,
        (arg, i): (NodeId, usize),
        alts: &[Member],
        ctx: Ctx,
    ) -> Result<Option<TypeId>, Refusal> {
        match self.tupled_function_pt(t, (arg, i), alts, ctx)? {
            Some(pt) => Ok(Some(pt)),
            None => self.reference_pt(t, (arg, i), alts),
        }
    }

    /// Finds the function type `(A, B) => ?` reference `arg`, applied to type arguments or not, at
    /// position `i` is typed against while `alts` are compared, if each alternative takes a
    /// function of parameters `A`, `B` there: `nullToNone` in `m.map(nullToNone)` of
    /// `def nullToNone[K, V](t: (K, V))`, where `map` takes `((String, String)) => B` and
    /// `((String, String)) => (K2, V2)`.
    fn reference_pt(
        self,
        t: &mut Typer,
        (arg, i): (NodeId, usize),
        alts: &[Member],
    ) -> Result<Option<TypeId>, Refusal> {
        let arg = unblocked_all(t.ast, arg);
        let reference = match *t.ast.tree(arg) {
            Tree::TypeApply { fun, .. } => fun,
            _ => arg,
        };
        if !matches!(t.ast.tree(reference), Tree::Ident { name } | Tree::Select { name, .. } if !name.is_type)
        {
            return Ok(None);
        }
        self.common_formal(t, arg, i, alts)
    }
}
