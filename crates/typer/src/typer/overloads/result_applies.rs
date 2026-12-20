// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! A parameterless alternative applied through the `apply` members of its result, when no method
//! takes the arguments (dotty's `applyMembers` and `retract` in `resolveOverloaded`).

use super::alternatives::{RESULT_APPLY, size_fits};
use super::applies::ApplyMember;
use super::poly_instances::mapped_info;
use super::{Resolution, Unchosen};
use crate::typer::Typer;
use names::nme;
use tasty::{Binder, Kind, SymbolId, Type, TypeId, Universe};

/// Finds the `apply` members of the result of parameterless method type `info` whose first
/// clause may take `n` arguments.
fn result_applies(t: &mut Typer, info: TypeId, n: usize) -> Vec<ApplyMember> {
    let value = match *t.u.ty(info) {
        Type::Poly { result, .. } | Type::ByName(result) => result,
        _ => info,
    };
    let mut applies = Vec::new();
    for apply in t.type_members(value, nme::APPLY) {
        t.complete(apply);
        let apply_info = t.u.info(apply);
        if let Some((_, aps)) = t.u.param_clauses(apply_info).into_iter().next()
            && size_fits(t, apply, &aps, n)
        {
            applies.push(ApplyMember { apply, value, info });
        }
    }
    applies
}

/// Checks whether alternative `alt` of type `info` is parameterless and its result has no `apply`
/// member a class declares, as `def f: [B] => B => B`, whose `apply` is a refinement's: dotty
/// drops such an alternative where it resolves the alternatives without their leading `using`
/// clauses (`applyMembers`, then `resolveMapped`, which drops a member without a symbol).
pub fn without_apply_member(t: &mut Typer, alt: SymbolId, info: TypeId) -> bool {
    let info = mapped_info(t, info, alt);
    if !t.u.param_clauses(info).is_empty() {
        return false;
    }
    let value = match *t.u.ty(info) {
        Type::Poly { result, .. } | Type::ByName(result) => result,
        _ => info,
    };
    t.type_members(value, nme::APPLY).is_empty()
}

impl Resolution {
    /// Finds the `apply` members that may take `n` arguments of the result of alternative `s`, none
    /// if it has parameters: those of `Handler[F]` for `f[F]` of `def f[G[_]]: Handler[G]`.
    pub fn alternative_applies(self, t: &mut Typer, s: SymbolId, n: usize) -> Vec<ApplyMember> {
        let tpe = t.ref_type(self.prefix, s);
        let info = t.method_info(tpe).unwrap_or(tpe);
        let info = mapped_info(t, info, s);
        if t.u.param_clauses(info).is_empty() { result_applies(t, info, n) } else { Vec::new() }
    }

    /// Drops the `apply` members from `applies` that the shapes of the arguments of `proto` do not
    /// fit: `(s, t) => s` excludes `def apply(ctx: String)` of the result of
    /// `def f[F[_]]: Handler[F]` (dotty's `narrowByShapes` over the alternatives `applyMembers`
    /// expands).
    pub fn retain_by_shapes(self, t: &mut Typer, applies: &mut Vec<ApplyMember>, proto: usize) {
        applies.retain(|&a| {
            let member = Resolution { prefix: Some(params_approximated(t, a)), ..self };
            !matches!(member.shapes_exclude(t, &[a.apply], proto), Ok(true))
        });
    }

    /// Chooses the parameterless method of `methods` whose result has `apply` members taking as
    /// many arguments as `proto`, if it is the only one, as `v(x => x)` among `def v: Test0` and
    /// `def v[T]: Test1[Int]` with `Test1` taking a function, once the arguments select one of
    /// those members; refuses a result type that mentions the method's type parameters.
    pub fn result_apply_alternative(
        self,
        t: &mut Typer,
        methods: &[SymbolId],
        proto: usize,
    ) -> Result<SymbolId, Unchosen> {
        let n = t.protos[proto].args.len();
        let mut owners = Vec::new();
        for &s in methods {
            let applies = self.alternative_applies(t, s, n);
            if let Some(&first) = applies.first() {
                owners.push((s, first, applies.iter().map(|a| a.apply).collect::<Vec<_>>()));
            }
        }
        let [(s, first, ref applies)] = owners[..] else { return Err(RESULT_APPLY.into()) };

        let value = params_approximated(t, first);
        Resolution { prefix: Some(value), ..self }.choose(t, applies)?;
        Ok(s)
    }
}

/// The result type `member` is a member of, the type parameters of its polymorphic alternative
/// made wildcards of their bounds, unbounded where the bounds refer to those parameters (dotty's
/// `wildApprox` of the result in `applyMembers`).
pub fn params_approximated(t: &mut Typer, member: ApplyMember) -> TypeId {
    let Some(poly) = t.u.poly(member.info) else { return member.value };
    let binder = poly.binder;
    let bounds: Vec<TypeId> = poly.params.iter().map(|&(_, b)| b).collect();
    t.u.map_type(member.value, &mut |u, part| {
        let bound = param_bound(u, part, member.info, binder, &bounds)?;
        let dependent =
            u.any_part_mut(bound, &mut |u, p| param_bound(u, p, member.info, binder, &bounds).is_some());
        let bound = Some(bound).filter(|&x| !dependent && matches!(u.ty(x), Type::Bounds(..)));
        Some(u.intern_type(Type::Wildcard(bound)))
    })
}

/// Finds the bounds of `part` if it is a type parameter of the alternative of polymorphic type
/// `info`: a reference to `binder`, whose parameters have `bounds`, or the parameter's symbol, as
/// in the result type of a method read from TASTy.
fn param_bound(
    u: &mut Universe,
    part: TypeId,
    info: TypeId,
    binder: Binder,
    bounds: &[TypeId],
) -> Option<TypeId> {
    if let Some((b, i)) = u.param_ref(part) {
        return bounds.get(i as usize).copied().filter(|_| b == binder);
    }
    let Type::Sym(None, s) = *u.ty(part) else { return None };
    let owner = u.symbol(s).owner.filter(|_| u.symbol(s).kind == Kind::TypeParam)?;
    (u.info(owner) == info).then(|| u.info(s))
}
