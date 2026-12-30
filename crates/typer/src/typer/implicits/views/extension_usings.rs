// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Implicits.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The `using` clauses after the receiver of an extension method a view search considers.

use super::super::super::{Refusal, Typer};
use super::super::candidates::Candidate;
use super::super::misfits::NOT_FOUND;
use super::super::search::AMBIGUOUS;
use super::fallback::receiver_clause;
use super::view_kinds::extension_members;
use super::{Goal, ViewSearch};
use crate::typer::dependent_params::{applied_result, mentions_params};
use tasty::{Binder, NameId, SymbolId, TypeId, VarId};

impl ViewSearch<'_> {
    /// Checks that extension method `name` of `container` may serve call `proto`: what follows a
    /// `using` clause after its receiver, a method as its function, conforms to the type expected of
    /// the call or has the member selected of it, so that no `run(using N)(f: Int => Int): String`
    /// serves `val s: String = a.run(f)` (dotty's `adapt` with a deepened `FunProto`, its
    /// `constrainResult`).
    pub fn call_result_fits(
        &self,
        t: &mut Typer<'_>,
        container: Candidate,
        name: &str,
        proto: usize,
    ) -> bool {
        let value = t.ref_type(container.prefix, container.sym);
        let info = t.method_info(value).unwrap_or(value);
        let stripped = t.strip_implicit(info);
        let value = if stripped == info { value } else { stripped };
        let methods = extension_members(t, value, name).unwrap_or_default();
        let [method] = methods[..] else { return true };
        let (pt, member) = (t.protos[proto].pt, t.protos[proto].member);

        let (fits, clean) = t.speculatively(|t| {
            let selected = t.ref_type(Some(value), method);
            let info = t.method_info(selected).unwrap_or(selected);
            let Some(rest) = receiver_clause(t, method, info).and_then(|c| c.rest) else { return true };
            let rest = if t.u.poly(rest).is_some() { t.poly_instance(rest, method, false) } else { rest };
            if t.u.method(rest).is_none_or(|m| !m.implicit) {
                return true;
            }
            let Some((selected, _)) = member else {
                return t.constrain_applied_result(Some(method), rest, pt).unwrap_or(true);
            };
            let applied = t.strip_implicit(rest);
            let Some(clause) = t.u.method(applied) else { return true };
            let mut parts = clause.param_types();
            parts.push(clause.result);
            let selected = t.text(selected).to_owned();
            let function = t.function_of_kind(parts, false);
            function.is_ok_and(|f| !t.type_members(f, &selected).is_empty())
        });
        fits || !clean
    }

    /// Checks that implicit arguments exist for the using clause `result` after the receiver
    /// clause of binder `binder` of extension method `method`, as `(using Has[F])` of `shown` in
    /// `given Ops[List]`, unless the call passes them or type arguments; a parameter whose type
    /// mentions a value parameter of `method` is not checked, nor may one be missing if `method` has
    /// default arguments. The type variables `of_receiver`, in the receiver's type, are instantiated
    /// first, as `T` of `extension [T](x: Expr[T]) def value(using FromExpr[T])`. An argument found
    /// decides the type variables of those after it, as `E` in `(using Elem[X, E], N[E])`. One of an
    /// open type is ambiguous where several givens fit it, as `N[B]` of
    /// `extension (a: A) def run[B](using N[B])(f: Int => B)`.
    pub fn using_args_exist(
        &self,
        t: &mut Typer<'_>,
        (binder, result): (Binder, TypeId),
        method: SymbolId,
        of_receiver: Vec<VarId>,
    ) -> Result<(), Refusal> {
        let unchecked = match self.goal {
            Goal::Call(_, proto) => t.protos[proto].using,
            Goal::TypeApplied(_) => true,
            _ => false,
        };
        if unchecked {
            return Ok(());
        }
        let result = if t.u.poly(result).is_some() { t.poly_instance(result, method, false) } else { result };
        let Some(clause) = t.u.method(result).filter(|m| m.implicit) else { return Ok(()) };
        let (inner, params) = (clause.binder, clause.params.to_vec());
        let (names, formals): (Vec<NameId>, Vec<TypeId>) = params.into_iter().unzip();
        t.instantiate_vars_in(&of_receiver, &formals)?;
        let at = t.tpd.span(self.tree).start_pos();
        let mut found: Vec<TypeId> = Vec::new();
        for formal in formals {
            let formal = applied_result(t.u, formal, (inner, &names), Some(method), &found);
            let dependent =
                [binder, inner].into_iter().any(|b| mentions_params(t.u, formal, b, Some(method)));
            if dependent {
                return Ok(());
            }
            let defined = t.types().is_fully_defined(formal);
            match t.implicit_found(formal, at, self.ctx, 1) {
                Ok(Some(arg)) => found.push(t.tpd.tpe(arg)),
                Ok(None) if !t.has_defaults(method) => return Err(NOT_FOUND),
                Err(r) if defined || r == AMBIGUOUS => return Err(r),
                Ok(None) | Err(_) => found.push(formal),
            }
        }
        Ok(())
    }
}
