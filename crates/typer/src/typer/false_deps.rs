// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! The result of a method type with the aliases selected from its parameters dealiased (dotty's
//! `TermLambda.resultType` for `FalseDeps`).

use super::Typer;
use super::dependent_params::{clause_param, mentions_clause_params};
use super::dependent_results::has_wildcard;
use tasty::{Binder, Kind, NameId, SymbolId, Type, TypeId, Universe};

/// How many rounds of dealiasing `without_false_deps` takes at most.
pub const MAX_DEALIAS_ROUNDS: usize = 8;

impl Typer<'_> {
    /// Result `t` of the method type of binder `binder` and parameters `params` of method `method`
    /// with the aliases selected from parameters dealiased, if that leaves no reference to a
    /// parameter, else `t` (dotty's `TermLambda.resultType` for `FalseDeps`). An alias selected
    /// from a parameter of the clause is seen from the parameter's type in the method type, as
    /// `y.TT` of `def foo[U](y: C[U])(z: y.TT)` with `class C[T] { type TT = T }` gives the type
    /// variable for `U`, and `x.A` of `def co(x: Co[?]) = x.a` with `class Co[+A](val a: A)`
    /// gives `Any`. A type lambda alias applied to arguments is beta-reduced, as `t.F[Int]` of
    /// `def a(t: T { type F[x] = List[x] })(x: t.F[Int])` gives `List[Int]`.
    pub fn without_false_deps(
        &mut self,
        t: TypeId,
        (binder, params): (Binder, &[(NameId, TypeId)]),
        method: Option<SymbolId>,
    ) -> TypeId {
        let names: Vec<NameId> = params.iter().map(|&(n, _)| n).collect();
        let clause = (binder, &names[..]);
        if !mentions_clause_params(self.u, t, clause, method) {
            return t;
        }
        let mut current = t;
        for _ in 0..MAX_DEALIAS_ROUNDS {
            self.complete_type_members(current);
            let next =
                self.u.map_type(current, &mut |u, part| dealiased_member(u, part, (binder, params), method));
            if next == current {
                break;
            }
            current = next;
        }
        if mentions_clause_params(self.u, current, clause, method) { t } else { current }
    }

    /// Returns method type `t` of method `method` with the false dependencies of its results on
    /// the parameters of each clause dealiased, as `(y: C[String])(z: y.TT): Unit` becomes
    /// `(y: C[String])(z: String): Unit` (dotty's `resultType` of a method type with `FalseDeps`).
    pub fn with_false_deps_dealiased(&mut self, t: TypeId, method: Option<SymbolId>) -> TypeId {
        let Type::Method { binder, params, result, implicit, contextual } = *self.u.ty(t) else { return t };
        let params = self.u.params_of(params).to_vec();
        let dealiased = self.without_false_deps(result, (binder, &params), method);
        let dealiased = self.with_false_deps_dealiased(dealiased, method);
        match dealiased == result {
            true => t,
            false => self.u.intern_method(binder, &params, dealiased, implicit, contextual),
        }
    }
}

/// Determines the alias type member selection `part` stands for when its prefix refers to a
/// parameter of `params` of binder `binder` of method `method`, unless the alias, or the body of a
/// type lambda it is, has a wildcard that neither the member's declared alias nor a refinement
/// alias of the parameter's type has, as `t.F[Int]` of `(t: T { type F[x] = Map[x, ?] })` gives
/// `Map[Int, ?]`.
fn dealiased_member(
    u: &mut Universe,
    part: TypeId,
    (binder, params): (Binder, &[(NameId, TypeId)]),
    method: Option<SymbolId>,
) -> Option<TypeId> {
    let names: Vec<NameId> = params.iter().map(|&(n, _)| n).collect();
    if let Type::TypeRef(pre, name) = *u.ty(part) {
        let i = clause_param(u, pre, (binder, &names), method)?;
        let seen = alias_seen_from_param(u, (pre, part), params[i].1)?;
        let refined = refined_alias(u, params[i].1, name);
        return (refined || !has_wildcard_in_body(u, seen)).then_some(seen);
    }
    let Some((Some(pre), s)) = u.sym_ref(part) else { return None };
    let member = matches!(u.symbol(s).kind, Kind::Type | Kind::TypeParam);
    if !member || !mentions_clause_params(u, pre, (binder, &names), method) {
        return None;
    }
    let (seen, refined) = match clause_param(u, pre, (binder, &names), method) {
        Some(i) => {
            let name = u.symbol(s).name.clone();
            let name = u.intern_name(&name);
            (alias_seen_from_param(u, (pre, part), params[i].1)?, refined_alias(u, params[i].1, name))
        }
        None => (u.referenced_alias(part)?, false),
    };
    let declared = refined || u.alias_of(s).is_some_and(|a| has_wildcard(u, a));
    (declared || !has_wildcard_in_body(u, seen)).then_some(seen)
}

/// Whether a refinement of parameter type `info` gives type member `name` an alias (dotty's
/// `goRefined`).
fn refined_alias(u: &mut Universe, info: TypeId, name: NameId) -> bool {
    let info = u.by_name(info).unwrap_or(info);
    u.refinement_named(info, name).is_some_and(|r| u.type_alias(r).is_some())
}

/// Whether `t`, or the body of type lambda `t`, has a wildcard type argument or is one.
fn has_wildcard_in_body(u: &Universe, t: TypeId) -> bool {
    let body = u.lambda(t).map_or(t, |l| l.result);
    has_wildcard(u, body)
}

/// Determines the alias that type member selection `member` of parameter reference `param`
/// names, by symbol or by name, seen from a skolem of the parameter's type `info` that stands for
/// `param` (dotty's `TermParamRef.underlying`).
pub fn alias_seen_from_param(
    u: &mut Universe,
    (param, member): (TypeId, TypeId),
    info: TypeId,
) -> Option<TypeId> {
    let info = u.by_name(info).unwrap_or(info);
    let skolem = u.fresh_skolem(info);
    let selected = match *u.ty(member) {
        Type::Sym(_, s) => Type::Sym(Some(skolem), s),
        Type::TypeRef(_, n) => Type::TypeRef(skolem, n),
        _ => return None,
    };
    let selected = u.intern_type(selected);
    let alias = u.referenced_alias(selected)?;
    Some(u.map_type(alias, &mut |_, part| (part == skolem).then_some(param)))
}
