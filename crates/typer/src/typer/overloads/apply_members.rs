// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Alternatives that are no methods stand for the `apply` members of their values (dotty's
//! `applyMembers` and `retract` in `resolveOverloaded`).

use super::mapped::mapped_alternative;
use super::{Resolution, Unchosen};
use crate::typer::{Pt, Typer};
use names::nme;
use tasty::{Binder, Kind, Symbol, SymbolId, Type, TypeId, Universe};

/// An `apply` member and its type seen from the value it is selected of.
type Apply = (SymbolId, TypeId);

impl Resolution {
    /// Checks whether `alt` takes no arguments itself: a value, or a method without parameter
    /// clauses as `def f: Int => Int` or `def f[A]: A => A` (dotty's `tryApply`).
    pub fn applies_by_member(self, t: &mut Typer, alt: SymbolId) -> bool {
        let info = self.alt_type(t, alt);
        let info = t.u.strip_poly(info);
        t.u.method(info).is_none()
    }

    /// Chooses the alternative of `alts` that the arguments of `proto` select where some take
    /// none themselves: each of those stands for the `apply` members of its value, as
    /// `def g: R` beside `def g(o: Any)` for `R`'s `def apply(s: String)`, which are compared with
    /// the methods by the usual rules, and is chosen if one of them is. One whose value has no
    /// `apply` is never chosen. The error of an ambiguous call names the alternatives themselves.
    pub fn resolve_by_apply_members(
        self,
        t: &mut Typer,
        alts: &[SymbolId],
        proto: usize,
    ) -> Result<SymbolId, Unchosen> {
        let mut expanded = Vec::new();
        for &alt in alts {
            let info = self.alt_type(t, alt);
            if !self.applies_by_member(t, alt) {
                expanded.push((mapped_alternative(t, alt, info, 0), alt));
                continue;
            }
            for (apply, seen) in self.apply_members(t, alt, info) {
                expanded.push((mapped_alternative(t, apply, seen, 0), alt));
            }
        }

        let copies: Vec<SymbolId> = expanded.iter().map(|&(c, _)| c).collect();
        let retract = |s: SymbolId| expanded.iter().find(|&&(c, _)| c == s).map_or(s, |&(_, a)| a);
        let nested = Resolution { prefix: None, pt: Pt::Fun(proto), ..self };
        nested.resolve(t, copies, proto).map(retract).map_err(|e| Unchosen {
            ambiguous: e.ambiguous.map(|tied| {
                let mut tied: Vec<SymbolId> = tied.into_iter().map(retract).collect();
                tied.dedup();
                tied
            }),
            ..e
        })
    }

    /// Chooses among `syms`, none of which nor whose `apply` members take the arguments, the only
    /// one that takes none itself and whose value has an `apply` member, which is then called
    /// with them, as `op: R` beside `op(x: String)` for `s op (1, 2)` and `R`'s
    /// `apply(t: (Int, Int))`, which takes them as a tuple (dotty's `tryInsertApplyOrImplicit`
    /// in `adaptOverloaded`); `None` if there is not exactly one.
    pub fn with_inserted_apply(self, t: &mut Typer, syms: &[SymbolId]) -> Option<SymbolId> {
        let mut applied = syms.iter().copied().filter(|&alt| {
            let info = self.alt_type(t, alt);
            self.applies_by_member(t, alt) && !self.apply_members(t, alt, info).is_empty()
        });
        let (Some(only), None) = (applied.next(), applied.next()) else { return None };
        Some(only)
    }

    /// Finds the `apply` members of the value of `alt` of type `info`: those its class declares,
    /// else that of a polymorphic function type, `[x] => List[x] => Int`, or of a refinement,
    /// `{ def apply(i: Int): String }`, as a symbol without an owner, entered nowhere.
    pub fn apply_members(self, t: &mut Typer, alt: SymbolId, info: TypeId) -> Vec<Apply> {
        let value = match *t.u.ty(info) {
            Type::Poly { .. } => params_approximated(t, info),
            Type::ByName(result) => result,
            _ if t.u.symbol(alt).kind == Kind::Def => info,
            _ => t.ref_type(self.prefix, alt),
        };
        let declared = t.type_members(value, nme::APPLY);
        if !declared.is_empty() {
            let mut seen = Vec::new();
            for apply in declared {
                t.complete(apply);
                let tpe = t.ref_type(Some(value), apply);
                seen.push((apply, t.method_info(tpe).unwrap_or(tpe)));
            }
            return seen;
        }
        let apply = t.u.intern_name(nme::APPLY);
        let refined =
            t.u.poly_function_apply_of(value).or_else(|| t.u.refinement_or_bound_named(value, apply));
        match refined {
            Some(info) if t.u.method(t.u.strip_poly(info)).is_some() => vec![(refinement_apply(t.u), info)],
            _ => Vec::new(),
        }
    }
}

/// Makes a symbol for the `apply` a refinement gives, without an owner, entered nowhere.
fn refinement_apply(u: &mut Universe) -> SymbolId {
    u.define(Symbol {
        name: nme::APPLY.to_owned(),
        kind: Kind::Def,
        owner: None,
        flags: Default::default(),
        target: None,
        is_extern: false,
        name_kind: Default::default(),
        decls: Vec::new(),
        tree: None,
    })
}

/// The result of polymorphic type `info`, its type parameters made wildcards of their bounds,
/// unbounded where the bounds refer to those parameters (dotty's `wildApprox` of the result in
/// `applyMembers`).
fn params_approximated(t: &mut Typer, info: TypeId) -> TypeId {
    let Some(poly) = t.u.poly(info) else { return info };
    let (binder, result) = (poly.binder, poly.result);
    let bounds: Vec<TypeId> = poly.params.iter().map(|&(_, b)| b).collect();
    let result = t.u.by_name(result).unwrap_or(result);
    t.u.map_type(result, &mut |u, part| {
        let bound = param_bound(u, part, info, binder, &bounds)?;
        let dependent = u.any_part_mut(bound, &mut |u, p| param_bound(u, p, info, binder, &bounds).is_some());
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
