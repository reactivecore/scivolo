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
use tasty::{Type, TypeId};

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
        let p = t.zonk(p);
        let type_param = t.u.sym_of(p).filter(|&s| t.u.symbol(s).owner == Some(alt));
        let fits = match type_param.map(|s| t.u.info(s)) {
            Some(info) => {
                let tuple = params_tuple(t, &params, ctx)?;
                let bounds = t.u.bounds(info);
                bounds.is_some_and(|(lo, hi)| t.u.is_subtype(lo, tuple) && t.u.is_subtype(tuple, hi))
            }
            None => t.correct_product(p, &params, ctx)?.is_some(),
        };
        if fits {
            return Ok(true);
        }
    }
    Ok(false)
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
