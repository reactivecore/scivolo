// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/TypeAssigner.scala
//! Parameter and result types of applications of dependent methods (dotty's
//! `TermLambda.resultType`, `safeSubstParam` in `matchArgs` and `safeSubstParams` in `assignType`).

use super::dependent_params::{
    applied_result, clause_param, has_false_dependency, mentions_clause_params, mentions_params,
    mentions_params_except, singleton_args,
};
use super::param_substitution::substituted;
use super::skolem_unions::joined_skolems;
use super::{Refusal, Typer};
use crate::tpd::{TNodeId, Tree as T};
use tasty::{Binder, Kind, NameId, SymbolId, Type, TypeId, TypeVars};

impl Typer<'_> {
    /// Whether parameter type `p` is by-name or refers to a parameter it does not bind.
    pub fn is_special_param(&mut self, p: TypeId) -> bool {
        if self.u.by_name(p).is_some() {
            return true;
        }
        let mut bound = Vec::new();
        self.u.for_each_part(p, &mut |u, part| {
            if let Some(b) = u.poly(part).or_else(|| u.method(part)).or_else(|| u.lambda(part)) {
                bound.push(b.binder);
            }
        });
        self.u.any_part(p, &mut |u, part| u.param_ref(part).is_some_and(|(b, _)| !bound.contains(&b)))
    }

    pub fn applied_result(
        &mut self,
        t: TypeId,
        params: (Binder, &[NameId]),
        method: Option<SymbolId>,
        args: &[TypeId],
    ) -> TypeId {
        applied_result(self.u, t, params, method, args)
    }

    pub fn mentions_params(&mut self, t: TypeId, binder: Binder, method: Option<SymbolId>) -> bool {
        mentions_params(self.u, t, binder, method)
    }

    /// Whether `t` refers to a parameter of the clause of binder `binder` and parameter names
    /// `names` of method `method`.
    pub fn mentions_clause_params(
        &mut self,
        t: TypeId,
        clause: (Binder, &[NameId]),
        method: Option<SymbolId>,
    ) -> bool {
        mentions_clause_params(self.u, t, clause, method)
    }

    /// Whether one of `formals` of the clause `clause` of method `method` refers to an earlier
    /// parameter of the clause; `Err` for a formal outside the subset: by-name inside, referring
    /// to a parameter of another clause but those `applied`, or to its own clause unless the
    /// arguments are `untyped`, not typed by overloading resolution.
    pub fn param_dependent(
        &mut self,
        formals: &[TypeId],
        (clause, method): ((Binder, &[NameId]), Option<SymbolId>),
        applied: &[SymbolId],
        untyped: bool,
    ) -> Result<bool, Refusal> {
        let mut dependent = false;
        for &p in formals {
            let own = self.mentions_clause_params(p, clause, method);
            dependent |= own;
            if own && !untyped
                || !own
                    && (self.is_special_param(p)
                        || mentions_params_except(self.u, p, clause.0, method, applied))
            {
                return Err(Refusal::gap("dependent parameter"));
            }
        }
        Ok(dependent)
    }

    /// Formal `formal` of the clause `clause` of method `method` with the types of the arguments
    /// `before` typed so far substituted for its parameters.
    pub fn dependent_formal(
        &mut self,
        formal: TypeId,
        (clause, method): ((Binder, &[NameId]), Option<SymbolId>),
        before: &[TNodeId],
    ) -> TypeId {
        let types: Vec<TypeId> = before.iter().map(|&a| self.tpd.tpe(a)).collect();
        let formal = applied_result(self.u, formal, clause, method, &types);
        self.complete_type_members(formal);
        self.join_selected_unions(formal);
        formal
    }

    /// The result type of call `f` of method `method` after it or its arguments were lifted, the
    /// lifted arguments `args` substituted for its parameters (dotty's `safeSubstParams` on the
    /// arguments of `liftArgs`), with what it substituted.
    pub fn lifted_dependent_result(
        &mut self,
        f: TNodeId,
        method: Option<SymbolId>,
        args: &[TNodeId],
    ) -> Option<(TypeId, Vec<TypeId>)> {
        let tpe = self.tpd.tpe(f);
        let info = self.method_info(tpe).unwrap_or(tpe);
        let Type::Method { binder, params, result, .. } = *self.u.ty(info) else { return None };
        let params = self.u.params_of(params).to_vec();
        let result = self.without_false_deps(result, (binder, &params), method);
        let values: Vec<TNodeId> = (args.iter())
            .map(|&a| match *self.tpd.tree(a) {
                T::NamedArg { arg, .. } => arg,
                _ => a,
            })
            .collect();
        self.dependent_result(result, (binder, &params), method, &values)
    }

    /// Result `t` of a method of parameters `params` applied to the typed arguments `args`, if
    /// there is one argument per parameter and `t` has no false dependency on them, with what it
    /// substituted for the parameters (`singleton_args`).
    pub fn dependent_result(
        &mut self,
        t: TypeId,
        (binder, params): (Binder, &[(NameId, TypeId)]),
        method: Option<SymbolId>,
        args: &[TNodeId],
    ) -> Option<(TypeId, Vec<TypeId>)> {
        let types: Vec<TypeId> = args.iter().map(|&a| self.tpd.tpe(a)).collect();
        let names: Vec<NameId> = params.iter().map(|&(n, _)| n).collect();
        let formals: Vec<TypeId> = params.iter().map(|&(_, p)| self.zonked_upper(p)).collect();
        if types.len() != params.len() || has_false_dependency(self.u, t, (binder, &names), method, &formals)
        {
            return None;
        }
        for &a in &types {
            let widened = self.u.widen(a);
            if let Some(c) = self.u.class_symbol(widened) {
                self.complete(c);
            }
        }
        let singletons = singleton_args(self.u, t, (binder, &names), method, &types);
        let param = |u: &tasty::Universe, part: TypeId| clause_param(u, part, (binder, &names), method);
        let result = substituted(self.u, t, &param, &singletons);
        self.complete_type_members(result);
        self.join_selected_unions(result);
        Some(self.joined_but_last(result, singletons))
    }

    /// Replaces the skolems of unions with equal parts in result `t` and in `singletons`, which
    /// were substituted in it, by those of the joined unions, but the one of the last argument
    /// unless `t` is a method type (dotty's `safeSubstParams`, which substitutes one parameter
    /// after the other and so maps the skolems of those before).
    fn joined_but_last(&mut self, t: TypeId, mut singletons: Vec<TypeId>) -> (TypeId, Vec<TypeId>) {
        let kept = usize::from(!matches!(self.u.ty(t), Type::Method { .. }));
        let joining = singletons.len().saturating_sub(kept);
        let mut joined = Vec::new();
        for s in &mut singletons[..joining] {
            let old = self.zonk(*s);
            let new = joined_skolems(self.u, old);
            if new != old {
                joined.push((old, new));
                *s = new;
            }
        }
        if joined.is_empty() {
            return (t, singletons);
        }
        let zonked = self.zonk(t);
        let replaced = self.u.map_type(zonked, &mut |_, part| {
            joined.iter().find(|&&(old, _)| old == part).map(|&(_, new)| new)
        });
        (replaced, singletons)
    }

    /// `t` zonked, an uninstantiated type variable as its upper bound, a type member a
    /// refinement of its prefix aliases as the alias.
    fn zonked_upper(&mut self, t: TypeId) -> TypeId {
        let mut t = self.zonk(t);
        if let Some(v) = self.u.var(t) {
            let (_, hi) = self.constraint.bounds(v);
            t = self.zonk(hi);
        }
        self.u.refinement_dealiased(t)
    }

    /// Completes the type members `t` selects.
    pub fn complete_type_members(&mut self, t: TypeId) {
        let mut members = Vec::new();
        self.u.for_each_part(t, &mut |u, part| {
            if let Some((Some(_), s)) = u.sym_ref(part)
                && u.symbol(s).kind == Kind::Type
            {
                members.push(s);
            }
        });
        members.into_iter().for_each(|s| self.complete(s));
    }
}

/// Whether `t` has a wildcard type argument or is one.
pub fn has_wildcard(u: &tasty::Universe, t: TypeId) -> bool {
    u.any_part(t, &mut |u, part| matches!(u.ty(part), Type::Bounds(..) | Type::Wildcard(_)))
}
