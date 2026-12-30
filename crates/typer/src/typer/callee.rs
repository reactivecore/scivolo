// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The function of an application adapted to its arguments (dotty's `adaptToArgs`).

use super::late_views::Call;
use super::{Pt, Typer};
use crate::tpd::{TNodeId, Tree as T};
use syntax::ast::{NodeId, Tree};

/// The function of a call adapted to its arguments.
pub enum Callee {
    /// The method the arguments are passed to, its type parameters instantiated.
    Function(TNodeId),
    /// The function applied to its leading `using` clauses, to be adapted next.
    Applied(TNodeId),
    /// The whole call, as `f` of a `f()` that drops the parentheses or a call of `applyDynamic`.
    Done(TNodeId),
    /// The error tree of the call: its function does not take the arguments.
    Failed(TNodeId),
}

impl Typer<'_> {
    /// Adapts `f`, the typed function of `call`, to the arguments: inserts the `apply` of a value,
    /// makes type variables for its type parameters, and applies leading `using` clauses unless
    /// the arguments are `using` ones themselves. Gives the whole call for one of `summonFrom`, of
    /// a value of a `Dynamic` type, or that drops `()`; an error tree where `f` is erroneous, is no
    /// function, no `apply` of it takes the arguments, or a `using` argument is missing.
    pub fn callee_of_args(&mut self, call: Call, f: TNodeId) -> Callee {
        let Call { id, fun, proto, pt, plain_ctx: fun_ctx, ctx, .. } = call;
        let once = !matches!(self.ast.tree(fun), Tree::Apply { .. });
        if self.protos[proto].args.is_empty() && once && self.drops_empty_args(f) {
            return Callee::Done(f);
        }
        let f = match self.with_apply(f, Pt::Fun(proto), fun_ctx) {
            Ok(f) if self.is_pending_dynamic(f) => {
                return Callee::Done(self.dynamic_apply(id, f, proto, pt, fun_ctx));
            }
            Ok(f) if self.is_error(f) => return self.erroneous_applied(id, f, proto),
            Ok(f) => f,
            Err(super::apply_insertion::NOT_APPLICABLE) => {
                match self.non_method_applied((id, fun), f, proto, fun_ctx) {
                    Ok(f) => f,
                    Err(error) => return self.erroneous_applied(id, error, proto),
                }
            }
            Err(what) => return Callee::Failed(self.unapplied((id, fun), f, what, Pt::Fun(proto), fun_ctx)),
        };
        if let Err(what) = self.untuple_unless_unary_clause(proto, f) {
            return Callee::Failed(self.unsupported(id, what));
        }

        if self.tpd.sym(f).is_some_and(|m| self.u.full_name(m) == crate::defn::SUMMON_FROM) {
            let args = self.protos[proto].args.clone();
            return Callee::Done(self.summon_from_applied(id, &args, pt, ctx));
        }

        let using = self.protos[proto].using;
        let typed = self.with_all_type_vars(f).inspect(|&g| self.constrain_result_past_using(g, using, pt));
        match typed.and_then(|f| Ok((f, self.with_using_args(f, using, Pt::Fun(proto), fun_ctx)?))) {
            Ok((f, g)) if g != f => {
                if let Err(what) = self.interpolate_zonked(g, Pt::Fun(proto), self.locked_vars) {
                    return Callee::Failed(self.unsupported(id, what));
                }
                Callee::Applied(self.inlined_transparent(g, Pt::Fun(proto), fun_ctx).unwrap_or(g))
            }
            Ok((f, _)) => match self.signature_polymorphic_call(f, proto) {
                Ok(f) => Callee::Function(f),
                Err(what) => Callee::Failed(self.unsupported(id, what)),
            },
            Err(what) => Callee::Failed(self.unsupported(id, what)),
        }
    }

    /// Applies erroneous function `f` of application `id` to the arguments of `proto`, typed for
    /// their errors.
    fn erroneous_applied(&mut self, id: NodeId, f: TNodeId, proto: usize) -> Callee {
        let args = self.type_args_of_erroneous(f, proto);
        let args = self.tpd.list(&args);
        let (span, tpe) = (self.ast.span(id), self.u.intern_type(tasty::Type::Error));
        Callee::Failed(self.tpd.node(T::Apply { fun: f, args }, span, Some(tpe), None))
    }
}
