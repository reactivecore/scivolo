// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! Function arguments taking their parameters as one tuple while overloads are compared (dotty's
//! `normArg` with `isCorrectUnaryFunction`).

use super::shapes::{closure_kind, formal_at, unblocked_all};
use super::{Member, Resolution};
use crate::ctx::Ctx;
use crate::defn::TUPLE;
use crate::typer::{Refusal, Typer};
use syntax::ast::{NodeId, Tree};
use tasty::{SymbolId, Type, TypeId};

impl Resolution {
    /// Finds the type `((A, B)) => ?` that function argument `arg` at position `i`, of parameters
    /// all with types `A` and `B`, is typed against while `alts` are compared if it takes them as
    /// one tuple (`takes_tuple`), as `(x: Int, y: Int) => x + y` against `((Int, Int)) => Int`.
    pub fn tupled_function_pt(
        self,
        t: &mut Typer,
        (arg, i): (NodeId, usize),
        alts: &[Member],
        ctx: Ctx,
    ) -> Result<Option<TypeId>, Refusal> {
        let arg = unblocked_all(t.ast, arg);
        let Tree::Function { args, .. } = *t.ast.tree(arg) else { return Ok(None) };
        let params = t.ast.items(args).to_vec();
        if params.iter().any(|&p| t.is_untyped_param(p)) || !takes_tuple(t, (arg, i), alts, ctx)? {
            return Ok(None);
        }

        let tuple = params_tuple(t, &params, ctx)?;
        let unknown = t.u.intern_type(Type::Wildcard(None));
        let contextual = closure_kind(t, arg)?;
        Ok(Some(t.function_of_kind(vec![tuple, unknown], contextual)?))
    }
}

/// Checks whether function argument `arg` at position `i` takes its parameters as one tuple: no
/// alternative of `alts` takes a function of as many parameters there and one takes a function of
/// a tuple that fits them (dotty's `normArg`), as `(a, b) => a + b` against `((Int, Int)) => Int`,
/// or of a type parameter whose bounds allow such a tuple, as `T => Int` for `T <: (Int, Int)`.
pub fn takes_tuple(
    t: &mut Typer,
    (arg, i): (NodeId, usize),
    alts: &[Member],
    ctx: Ctx,
) -> Result<bool, Refusal> {
    let Tree::Function { args, .. } = *t.ast.tree(arg) else { return Ok(false) };
    let params = t.ast.items(args).to_vec();
    if params.len() < 2 {
        return Ok(false);
    }

    let mut unary = Vec::new();
    for &(alt, prefix) in alts {
        let ps = formal_at(t, alt, i, prefix).map_or_else(Vec::new, |f| t.any_function_params(f));
        if ps.len() == params.len() {
            return Ok(false);
        }
        if let [p] = ps[..] {
            unary.push((alt, p));
        }
    }

    for (alt, p) in unary {
        if fits_params(t, (alt, p), &params, ctx)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Checks whether `formal`, the parameter type of lone method `alt` that function argument `f` is
/// passed for, is a function or single abstract method type of one tuple that fits the several
/// parameters of `f`, as `(a, b) => a` against `PartialFunction[(Int, Int), Int]` (dotty's
/// `typedFunctionValue`, whose `decomposeProtoFunction` splits such types). Of a tuple that names
/// type parameters of `alt`, which the other arguments may instantiate, only the arity counts.
pub fn formal_takes_tuple(
    t: &mut Typer,
    f: NodeId,
    (alt, formal): (SymbolId, TypeId),
    ctx: Ctx,
) -> Result<bool, Refusal> {
    let Tree::Function { args, .. } = *t.ast.tree(f) else { return Ok(false) };
    let params = t.ast.items(args).to_vec();
    if params.len() < 2 {
        return Ok(false);
    }

    let formal = t.function_type_in(formal).unwrap_or(formal);
    let formals = if closure_kind(t, f)? {
        t.context_function_parts(formal).map(|(ps, _)| ps)
    } else if let Some((ps, _)) = t.function_parts(formal, 1) {
        Some(ps)
    } else {
        t.sam_shape(formal, 1)?.map(|sam| sam.params)
    };
    let Some(&[p]) = formals.as_deref() else { return Ok(false) };

    let p = t.zonk(p);
    let p = t.u.bounds(p).map_or(p, |(lo, _)| lo);
    if t.u.sym_of(p).is_none() && t.mentions_own_type_params(p, alt) {
        return Ok(t.product_components(p).is_some_and(|product| product.elems.len() == params.len()));
    }
    fits_params(t, (alt, p), &params, ctx)
}

/// Checks whether `p`, the parameter type of a unary function `alt` takes, is a tuple that fits
/// `params`, or a type parameter of `alt` whose bounds allow one (dotty's
/// `isCorrectUnaryFunction`).
fn fits_params(
    t: &mut Typer,
    (alt, p): (SymbolId, TypeId),
    params: &[NodeId],
    ctx: Ctx,
) -> Result<bool, Refusal> {
    let p = t.zonk(p);
    let type_param = t.u.sym_of(p).filter(|&s| t.u.symbol(s).owner == Some(alt));
    let Some(type_param) = type_param else {
        return Ok(t.correct_product(p, params, ctx)?.is_some());
    };
    let tuple = params_tuple(t, params, ctx)?;
    let info = t.u.info(type_param);
    let bounds = t.u.bounds(info);
    Ok(bounds.is_some_and(|(lo, hi)| t.u.is_subtype(lo, tuple) && t.u.is_subtype(tuple, hi)))
}

/// Gives the tuple type of the declared types of `params`, a wildcard for one without a type.
fn params_tuple(t: &mut Typer, params: &[NodeId], ctx: Ctx) -> Result<TypeId, Refusal> {
    let mut elems = Vec::new();
    for &p in params {
        let elem = match *t.ast.tree(p) {
            Tree::ValDef { tpt, .. } if !t.is_untyped_param(p) => {
                let typed = t.typed_type(tpt, ctx);
                t.tpd.tpe(typed)
            }
            _ => t.u.intern_type(Type::Wildcard(None)),
        };
        elems.push(elem);
    }

    let name = format!("{TUPLE}{}", params.len());
    let tuple = t.resolve_full_name(&name, true).ok_or(Refusal::gap("tuple class"))?;
    Ok(crate::defn::applied(t.u, tuple, elems))
}
