// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! The tuple whose elements the parameters of a function value take where a function of one
//! parameter is expected.

use super::{Refusal, Typer};
use crate::ctx::Ctx;
use syntax::ast::{NodeId, Tree};
use tasty::TypeId;

/// A tuple type that fits the parameters of a function value.
pub struct CorrectProduct {
    /// The type of each element.
    pub elems: Vec<TypeId>,
    /// Whether an element is selected by `x(i)`, not by `x._i`.
    pub generic: bool,
}

impl Typer<'_> {
    /// Finds the elements of `formal`, the parameter type of an expected unary function, if it is
    /// a tuple of as many elements as there are `params`, each conforming to the type its
    /// parameter declares in `ctx`, if any (dotty's `ptIsCorrectProduct`): a `TupleN`, a chain
    /// `A *: B *: EmptyTuple`, a named tuple or a type bounded by one, also through aliases.
    /// The tuple may be by-name. Instantiates the type variables of `formal`; refuses one that
    /// cannot be.
    pub fn correct_product(
        &mut self,
        formal: TypeId,
        params: &[NodeId],
        ctx: Ctx,
    ) -> Result<Option<CorrectProduct>, Refusal> {
        let formal = self.fully_defined(formal)?;
        let formal = self.u.by_name(formal).unwrap_or(formal);
        let Some(product) = self.product_components(formal) else { return Ok(None) };
        if product.elems.len() != params.len() {
            return Ok(None);
        }

        for (&param, &elem) in params.iter().zip(&product.elems) {
            let Tree::ValDef { tpt, .. } = *self.ast.tree(param) else { return Ok(None) };
            if self.is_inferred_tpt(tpt) {
                continue;
            }
            let declared = self.typed_type(tpt, ctx);
            let declared = self.tpd.tpe(declared);
            if !self.u.is_subtype(elem, declared) {
                return Ok(None);
            }
        }
        Ok(Some(product))
    }

    /// Finds the elements of tuple type `t` (dotty's `tupleComponentTypes`), of a chain
    /// `A *: B *: T` with an unknown rest `T` those before it.
    pub fn product_components(&mut self, t: TypeId) -> Option<CorrectProduct> {
        let widened = self.u.widen(t);
        if let Some((_, elems)) = self.derived_named_tuple_parts(widened) {
            return Some(CorrectProduct { elems, generic: true });
        }

        let (mut elems, mut rest, mut generic) = (Vec::new(), t, false);
        loop {
            let dealiased = self.u.dealias(rest);
            let tuple = self.u.normalized(dealiased);
            generic |= tuple != rest;
            if let Some((_, values)) = self.derived_named_tuple_parts(tuple) {
                elems.extend(values);
                break;
            }
            let Some((tycon, args)) = self.u.applied(tuple).map(|(tycon, args)| (tycon, args.to_vec()))
            else {
                break;
            };
            let Some(class) = self.u.class_symbol(tycon) else { break };
            if self.is_tuple_class(class, args.len()) {
                elems.extend(args);
                break;
            }
            let [head, tail] = args[..] else { break };
            if self.u.full_name(class) != "scala.*:" {
                break;
            }
            elems.push(head);
            (rest, generic) = (tail, true);
        }
        (!elems.is_empty()).then_some(CorrectProduct { elems, generic })
    }
}
