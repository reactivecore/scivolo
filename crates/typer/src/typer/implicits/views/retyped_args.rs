// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The arguments of a failed call typed without expected types, for a view on its qualifier
//! (dotty's `FunProto.typedArgs`).

use super::super::super::Typer;
use super::super::super::overloads::{formal_of_arg, unknown_param_function, untyped_arg_type};
use super::super::super::trial::Trial;
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use syntax::ast::{NodeId, Tree};
use syntax::diag::{Diagnostic, Level};
use tasty::{SymbolId, Type, TypeId};

impl Typer<'_> {
    /// Types the arguments of `proto` that are not typed yet without an expected type, keeps them
    /// typed for the call that follows, and gives the types of all; a function with a parameter of
    /// unknown type stays untyped, of type `FunctionN[Any, …, Nothing]`. `Err` if typing one
    /// reports an error or a refusal, or gives one of an error type: in the code of `typeChecks`,
    /// the errors of all but those the failed call typed up to their implicit arguments.
    pub fn typed_alone(&mut self, proto: usize) -> Result<Vec<TypeId>, Vec<Diagnostic>> {
        let (args, ctx) = (self.protos[proto].args.clone(), self.protos[proto].ctx);
        let kept = self.protos[proto].typed.take().unwrap_or_else(|| vec![None; args.len()]);
        let before = Trial::start(self);
        let (mut typed, mut types, mut errors, mut erroneous) = (Vec::new(), Vec::new(), Vec::new(), false);
        for (&a, kept) in args.iter().zip(kept) {
            let reported = self.diags.items.len();
            let (tree, tpe) = match kept {
                Some(tree) => {
                    let tpe = self.zonk(self.tpd.tpe(tree));
                    (Some(tree), self.empty_method_result(tpe).unwrap_or(tpe))
                }
                None => match self.type_alone((proto, a), ctx) {
                    Some(alone) => alone,
                    None => {
                        erroneous = true;
                        (None, self.u.intern_type(Type::Error))
                    }
                },
            };
            erroneous |= before.failed(self);
            if erroneous && self.checked_code.is_none() {
                break;
            }
            if !self.lacks_implicit(proto, a) {
                let alone = self.diags.items[reported..].iter();
                errors.extend(alone.filter(|d| d.level == Level::Error).cloned());
            }
            typed.push(tree);
            types.push(tpe);
        }
        if erroneous {
            return Err(errors);
        }
        self.protos[proto].typed = Some(typed);
        self.keep_typed_args(proto);
        Ok(types)
    }

    /// Types argument `a` of `proto`, the value of a named one, without an expected type, and gives
    /// its tree and type; no tree for a function with a parameter of unknown type, and, with an unknown
    /// type, for a reference to several alternatives, as `f` of `x.m(f)`, that the failed call
    /// typed; `None` for one of an error type or a function whose type is not known.
    pub fn type_alone(&mut self, (proto, a): (usize, NodeId), ctx: Ctx) -> Option<(Option<TNodeId>, TypeId)> {
        if unknown_param_function(self, a).is_some() {
            return Some((None, untyped_arg_type(self, a, ctx).ok()?));
        }
        if self.is_kept_overloaded(proto, a) {
            return Some((None, self.u.intern_type(Type::Wildcard(None))));
        }
        let value = match *self.ast.tree(a) {
            Tree::NamedArg { arg, .. } => arg,
            _ => a,
        };
        let tree = self.unexpected_arg(value, ctx);
        let tpe = self.zonk(self.tpd.tpe(tree));
        (!self.is_error(tree)).then_some((Some(tree), tpe))
    }

    /// Checks whether the call of `syms`, members of `prefix`, with the arguments of `proto` failed
    /// by a function literal of another arity than the parameter's that has an error inside where
    /// its parameters take an error type (`errs_inside`), so that no view is tried (dotty's
    /// `FunProto.hasErrorArg`).
    pub fn functions_err_inside(
        &mut self,
        (prefix, syms): (TypeId, &[SymbolId]),
        proto: usize,
        ctx: Ctx,
    ) -> bool {
        let args = self.protos[proto].args.clone();
        let errs = args.iter().enumerate().any(|(i, &a)| {
            let Some(f) = unknown_param_function(self, a) else { return false };
            super::inner_errors::errs_inside(self, f) && self.misses_arity((prefix, syms), (f, &args, i))
        });
        errs && self.excluded_by_shapes((prefix, syms), proto, ctx)
    }

    /// Tells whether function value `f`, argument `i` of `args`, may be of another arity than the
    /// parameter it is passed for; not where the lone one of `syms`, members of `prefix`, has no
    /// such parameter, as for `p = x => x` and a `def m(q: Int => Int)`, so that the call failed
    /// before `f` was typed.
    fn misses_arity(
        &mut self,
        (prefix, syms): (TypeId, &[SymbolId]),
        (f, args, i): (NodeId, &[NodeId], usize),
    ) -> bool {
        let &[sym] = syms else { return true };
        let Tree::Function { args: params, .. } = *self.ast.tree(f) else { return true };
        let arity = self.ast.items(params).len();
        let formal = formal_of_arg(self, (sym, prefix), args, i);
        formal.is_some_and(|p| !self.takes_function_of(p, arity))
    }
}
