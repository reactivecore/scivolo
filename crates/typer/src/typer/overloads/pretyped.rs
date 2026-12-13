// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The arguments of an overloaded application typed before an alternative is chosen, functions
//! without parameter types against the parameter types all alternatives agree on (dotty's
//! `pretypeArgs`, `FunProto.typedArgs`).

use super::poly_instances::typed_unmapped;
use super::shapes::{closure_kind, formal_at, is_unknown_param_block, unblocked_all, unknown_param_function};
use super::{Member, Resolution};
use crate::ctx::Ctx;
use crate::tpd::TNodeId;
use crate::typer::unknown_params::UNTYPED_PARAM;
use crate::typer::{Pt, Refusal, Typer};
use syntax::ast::{NodeId, Tree};
use tasty::{ANY, NOTHING, Type, TypeId};

impl Resolution {
    /// Gives the types of the arguments of `proto`, typed once for alternatives `alts`; a
    /// function argument without parameter types that no common parameter type types, as
    /// `x => x` against `Int => Int` and `String => String`, as a function of unknown types.
    pub fn proto_arg_types(
        self,
        t: &mut Typer,
        proto: usize,
        alts: &[Member],
    ) -> Result<Vec<TypeId>, Refusal> {
        let args = self.pretyped_args(t, proto, alts)?;
        let mut arg_types = Vec::new();
        for (&a, &id) in args.iter().zip(&t.protos[proto].args.clone()) {
            arg_types.push(match a {
                Some(a) => {
                    let tpe = t.tpd.tpe(a);
                    t.zonk(tpe)
                }
                None => untyped_arg_type(t, id, t.protos[proto].ctx)?,
            });
        }
        Ok(arg_types)
    }

    /// Types the arguments of `proto` once: a function without parameter types against the
    /// function type of the parameter types all of `alts` agree on at its position, else left
    /// for the chosen alternative (`None`); the others without an expected type. Arguments that
    /// are no function literals, typed while a call to them is tried, stay typed if it fails.
    pub fn pretyped_args(
        self,
        t: &mut Typer,
        proto: usize,
        alts: &[Member],
    ) -> Result<Vec<Option<TNodeId>>, Refusal> {
        if let Some(typed) = &t.protos[proto].typed {
            return Ok(typed.clone());
        }
        let typed = match t.args_keepable(proto) {
            false => self.typed_args(t, proto, alts)?,
            true => t.trial_typed_args(proto, |t| self.typed_args(t, proto, alts))?,
        };
        t.protos[proto].typed = Some(typed.clone());
        Ok(typed)
    }
}

impl Typer<'_> {
    /// Tells whether `pretyped_args` keeps the arguments of `proto` typed when a call to them is
    /// tried and fails: none is a function literal, which it may type against a type the
    /// alternatives give.
    pub fn args_keepable(&self, proto: usize) -> bool {
        !self.protos[proto].args.iter().any(|&a| is_function_literal(self, a))
    }
}

impl Resolution {
    /// Types the arguments of `proto` for `pretyped_args`.
    fn typed_args(
        self,
        t: &mut Typer,
        proto: usize,
        alts: &[Member],
    ) -> Result<Vec<Option<TNodeId>>, Refusal> {
        let (args, ctx) = (t.protos[proto].args.clone(), t.protos[proto].ctx);
        let mut typed = Vec::new();
        for (i, &a) in args.iter().enumerate() {
            let inner = match *t.ast.tree(a) {
                Tree::NamedArg { arg, .. } => Some(arg),
                _ => None,
            };
            typed.push(match (unknown_param_function(t, a), inner) {
                (Some(_), Some(_)) => None,
                (Some(f), None) => {
                    self.common_formal(t, f, i, alts)?.map(|p| typed_unmapped(t, a, Pt::Type(p), ctx))
                }
                (None, inner) if t.is_sequence_arg(a) => Some(t.sequence_arg(inner.unwrap_or(a), None, ctx)),
                (None, None) if let Some(pt) = self.function_arg_pt(t, (a, i), alts, ctx)? => {
                    Some(typed_unmapped(t, unblocked_all(t.ast, a), Pt::Type(pt), ctx))
                }
                (None, inner) => {
                    let arg = inner.unwrap_or_else(|| unblocked_all(t.ast, a));
                    if is_unknown_param_block(t, arg) {
                        return Err(UNTYPED_PARAM);
                    }
                    Some(typed_unmapped(t, arg, Pt::Any, ctx))
                }
            });
        }
        Ok(typed)
    }

    /// Finds for function `f` without parameter types, or a reference, at position `i` the
    /// function or partial function type of the parameter types all of `alts` agree on there.
    pub fn common_formal(
        self,
        t: &mut Typer,
        f: NodeId,
        i: usize,
        alts: &[Member],
    ) -> Result<Option<TypeId>, Refusal> {
        let contextual = match t.ast.tree(f) {
            Tree::Function { .. } => closure_kind(t, f)?,
            _ => false,
        };

        let mut common: Option<Vec<TypeId>> = None;
        let mut partial = false;
        for &(alt, prefix) in alts {
            let Some(formal) = formal_at(t, alt, i, prefix) else { return Ok(None) };
            let pf = partial_function_arg(t, formal);
            partial |= pf.is_some();
            let ps = pf.map_or_else(|| t.any_function_params(formal), |a| vec![a]);
            match &common {
                _ if ps.is_empty() => return Ok(None),
                None => common = Some(ps),
                Some(c) => {
                    let same = c.len() == ps.len()
                        && c.iter().zip(&ps).all(|(&a, &b)| t.u.is_subtype(a, b) && t.u.is_subtype(b, a));
                    if !same {
                        return Ok(None);
                    }
                }
            }
        }

        let Some(common) = common else { return Ok(None) };
        let mut params = Vec::new();
        for p in common {
            params.push(t.fully_defined(p)?);
        }
        let unknown = t.u.intern_type(Type::Wildcard(None));
        if partial && matches!(t.ast.tree(f), Tree::Match { .. }) {
            return Ok(Some(t.partial_function_of(params[0], unknown)?));
        }
        params.push(unknown);
        Ok(Some(t.function_of_kind(params, contextual)?))
    }
}

/// Gives the type of argument `arg` of no type yet while alternatives are compared: a function
/// of its parameters' declared types, the others unknown, of an unknown result, as
/// `Function2[Char, ?, ?]` for `(x: Char, y) => x + y`; a case lambda of an unknown type
/// (dotty's `typedArgs` without forcing).
fn untyped_arg_type(t: &mut Typer, arg: NodeId, ctx: Ctx) -> Result<TypeId, Refusal> {
    let f = unknown_param_function(t, arg).ok_or(Refusal::gap("argument of an overload"))?;
    match *t.ast.tree(f) {
        Tree::Function { args, .. } => {
            let mut parts = Vec::new();
            for p in t.ast.items(args).to_vec() {
                parts.push(match *t.ast.tree(p) {
                    Tree::ValDef { tpt, .. } if !t.is_untyped_param(p) => {
                        let typed = t.typed_type(tpt, ctx);
                        t.tpd.tpe(typed)
                    }
                    _ => ANY,
                });
            }
            parts.push(NOTHING);
            Ok(t.function_of(parts)?)
        }
        _ => Ok(t.u.intern_type(Type::Wildcard(None))),
    }
}

/// Tells whether argument `a`, named or in braces, is a function or case lambda, which
/// `pretyped_args` may type against a type the alternatives give.
fn is_function_literal(t: &Typer, a: NodeId) -> bool {
    let a = match *t.ast.tree(a) {
        Tree::NamedArg { arg, .. } => arg,
        _ => a,
    };
    unknown_param_function(t, a).is_some()
        || matches!(t.ast.tree(unblocked_all(t.ast, a)), Tree::Function { .. })
}

/// Finds the argument type `A` of `tpe` if it is a `PartialFunction[A, B]`.
fn partial_function_arg(t: &mut Typer, tpe: TypeId) -> Option<TypeId> {
    if !t.is_partial_function(tpe) {
        return None;
    }
    let tpe = t.zonk(tpe);
    let tpe = t.u.dealias(tpe);
    let (_, args) = t.u.applied(tpe)?;
    (args.len() == 2).then(|| args[0])
}
