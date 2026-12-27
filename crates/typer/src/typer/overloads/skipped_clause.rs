// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala

use crate::typer::{Pt, Refusal, Typer};
use names::nme;
use tasty::{Binder, NameId, SymbolId, Type, TypeId, Universe};

/// The type parameters of the polymorphic types around a method type, by binder.
type TypeParams = [(Binder, Vec<(NameId, TypeId)>)];

/// The first parameter clause an alternative is mapped past.
pub struct Skipped<'a> {
    /// The alternative, or the copy of one it is.
    pub alt: SymbolId,
    /// The types of the arguments the clause is applied to.
    pub arg_types: &'a [TypeId],
    /// The type arguments that follow the clause.
    pub targs: &'a [TypeId],
    /// What is expected after the clause and `targs`.
    pub pt: Pt,
}

impl Skipped<'_> {
    /// Gives method type `info` after the clause, under its type parameters and those of `outer`,
    /// type parameters after the clause instantiated with as many type arguments (dotty's
    /// `skipParamClause`); none if `info` is no method or leaves a value that does not fit.
    pub fn skip_param_clause(
        &self,
        t: &mut Typer,
        info: TypeId,
        outer: &TypeParams,
    ) -> Result<Option<TypeId>, Refusal> {
        match *t.u.ty(info) {
            Type::Poly { binder, params, result } => {
                let params = t.u.params_of(params).to_vec();
                let scope: Vec<_> = outer.iter().cloned().chain([(binder, params.clone())]).collect();
                let Some(rt) = self.skip_param_clause(t, result, &scope)? else { return Ok(None) };
                let inner = t.u.poly(rt).map(|p| (p.binder, p.params.to_vec(), p.result));
                if let Some((inner, ps, result)) = inner.filter(|(_, ps, _)| ps.len() == self.targs.len()) {
                    let names: Vec<NameId> = ps.iter().map(|&(n, _)| n).collect();
                    let result = t.instantiate_poly(result, inner, &names, self.targs, Some(self.alt));
                    let result = self.fitting_value(t, result, &scope)?;
                    return Ok(result.map(|r| t.u.intern_poly(binder, &params, r)));
                }
                Ok(Some(flattened_poly(t.u, binder, params, rt)))
            }
            Type::Method { binder, params, result, .. } => {
                let names: Vec<NameId> = t.u.params_of(params).iter().map(|&(n, _)| n).collect();
                let method = t.mapped_alts.get(&self.alt).map_or(self.alt, |&(original, _)| original);
                let result = t.applied_result(result, (binder, &names), Some(method), self.arg_types);
                self.fitting_value(t, result, outer)
            }
            _ => Ok(None),
        }
    }

    /// Gives `result`, what the clause and type arguments leave: a method; where arguments
    /// follow, a value with `apply` members, as `ByRole[A]` for `def apply(c: Color): ByRole[A]`,
    /// the upper bound of one whose type is a type parameter of `outer`, none for a value of a
    /// class without them; any value where none follow.
    fn fitting_value(
        &self,
        t: &mut Typer,
        result: TypeId,
        outer: &TypeParams,
    ) -> Result<Option<TypeId>, Refusal> {
        let applied = matches!(self.pt, Pt::Fun(_));
        if !applied || matches!(t.u.ty(result), Type::Method { .. } | Type::Poly { .. }) {
            return Ok(Some(result));
        }
        let result = upper_bound(t.u, result, outer);
        match t.u.class_symbol(result) {
            _ if !t.type_members(result, nme::APPLY).is_empty() => Ok(Some(result)),
            Some(_) => Ok(None),
            None => Err(Refusal::gap("ambiguous overload resolved by an apply method of a later clause")),
        }
    }
}

/// Gives the upper bound of `tpe` if it is a type parameter of `outer`, that bound's if it is one
/// too, else `tpe`.
fn upper_bound(u: &Universe, tpe: TypeId, outer: &TypeParams) -> TypeId {
    let mut tpe = tpe;
    for _ in 0..=outer.iter().map(|(_, ps)| ps.len()).sum::<usize>() {
        let Some((binder, i)) = u.param_ref(tpe) else { break };
        let Some((_, params)) = outer.iter().find(|(b, _)| *b == binder) else { break };
        let Some((_, hi)) = params.get(i as usize).and_then(|&(_, bounds)| u.bounds(bounds)) else { break };
        tpe = hi;
    }
    tpe
}

/// Gives the polymorphic type of binder `binder`, parameters `params` and result `result`,
/// merged with `result` if that is polymorphic too, its parameters appended (dotty's
/// `PolyType.flatten`).
pub fn flattened_poly(
    u: &mut Universe,
    binder: Binder,
    params: Vec<(NameId, TypeId)>,
    result: TypeId,
) -> TypeId {
    let Some((inner, more, result)) = u.poly(result).map(|p| (p.binder, p.params.to_vec(), p.result)) else {
        return u.intern_poly(binder, &params, result);
    };
    let n = params.len() as u32;
    let mut shift = |t| {
        u.map_type(t, &mut |u, x| {
            let (_, i) = u.param_ref(x).filter(|&(b, _)| b == inner)?;
            Some(u.intern_type(Type::Param(binder, n + i)))
        })
    };
    let more: Vec<(NameId, TypeId)> = more.into_iter().map(|(name, bounds)| (name, shift(bounds))).collect();
    let result = shift(result);
    let params: Vec<_> = params.into_iter().chain(more).collect();
    u.intern_poly(binder, &params, result)
}
