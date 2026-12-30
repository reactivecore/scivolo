// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala

use super::overloads::unknown_param_function;
use super::{Pt, Typer, state::TyperMark};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::Tree;

impl Typer<'_> {
    /// Types the arguments of `proto`, of a call whose function `f` is erroneous, without an
    /// expected type for their errors and gives them, those typed before as they are, as the second
    /// `sh(new Plain)` of `w.c(sh(new Plain))(sh(new Plain))` or `missing` of `nope(missing)`;
    /// dotty reports none where `f` selects a member of an erroneous qualifier, as
    /// `f(1).g(missing)`, or refers to a definition of an erroneous type, as `m(missing)` for `def
    /// m = undefined`, nor in a function value with a parameter without a type or a case lambda,
    /// also in braces; of a sequence argument `xs*` only `xs` (dotty's `typedApply` with an
    /// `ErrorType` function, `FunProto.typedArgs`). Not after a refusal, which may have left `f`
    /// erroneous without an error. An argument refused outside the code of `typeCheckErrors` leaves
    /// its messages and the arguments after it out, not refused.
    pub fn type_args_of_erroneous(&mut self, f: TNodeId, proto: usize) -> Vec<TNodeId> {
        let erroneous_qualifier = match *self.tpd.tree(f) {
            T::Select { qualifier, .. } => {
                self.tpd.get(qualifier).tpe.is_some() && self.selects_from_error(qualifier)
            }
            _ => false,
        };
        let own_error = *self.u.ty(self.tpd.tpe(f)) == tasty::Type::Error;
        if !own_error || erroneous_qualifier || self.unsupported.is_some() {
            return Vec::new();
        }
        if let Some(typed) = &self.protos[proto].typed {
            return typed.iter().flatten().copied().collect();
        }
        let mut typed = Vec::new();
        let (args, ctx) = (self.protos[proto].args.clone(), self.protos[proto].ctx);
        for a in args {
            let arg = match *self.ast.tree(a) {
                Tree::NamedArg { arg, .. } => arg,
                _ => a,
            };
            if unknown_param_function(self, arg).is_some() {
                continue;
            }
            let arg = match *self.ast.tree(arg) {
                Tree::Typed { expr, .. } if self.is_sequence_arg(arg) => expr,
                _ => arg,
            };
            let before = TyperMark::trial(self);
            typed.push(self.typed(arg, Pt::Any, ctx));
            if self.unsupported.is_some() && self.checked_code.is_none() {
                before.abandon(self);
                return typed;
            }
            before.commit();
        }
        typed
    }

    /// Refuses the list of errors of the code of `typeChecks` if `f`, the function of a call, is
    /// selected from a call with an error inside that leaves a type argument `Nothing`, as the
    /// second `map` of `List("a").map(_.foo).map(_.bar)`: dotty takes the elements for `Any`.
    pub fn check_selected_from_error(&mut self, f: TNodeId) {
        if self.checked_code.is_none() || !self.diags.has_errors() {
            return;
        }
        let T::Select { qualifier, .. } = *self.tpd.tree(self.tpd.meth_part(f)) else { return };
        let Some(tpe) = self.tpd.get(qualifier).tpe.filter(|_| self.has_error_in(self.tpd.span(qualifier)))
        else {
            return;
        };
        let tpe = self.zonk(tpe);
        if self.u.any_part_mut(tpe, &mut |u, part| u.is_nothing(part)) {
            self.unlisted_messages();
        }
    }
}
