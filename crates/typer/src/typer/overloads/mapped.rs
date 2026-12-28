// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Overloaded alternatives resolved as copies of a different type (dotty's `resolveMapped`):
//! the type after their first clause (`skipParamClause`) or without their leading implicit
//! clauses (`stripImplicit`).

use super::poly::poly_arg_types;
use super::skipped_clause::{Skipped, flattened_poly};
use super::{Member, Resolution, Unchosen};
use crate::typer::{Pt, Typer};
use tasty::{Kind, NameId, Symbol, SymbolId, Type, TypeId, Universe};

/// An alternative's copy, paired with the alternative.
type Mapped = (SymbolId, SymbolId);

impl Resolution {
    /// Chooses the alternative of `alts`, applicable to the arguments of `proto`, by what follows
    /// the application, `poly` its poly proto if that starts with type arguments:
    /// - the arguments of the next clause, as `f(1)("a")` among `def f(x: Int)(y: Int)` and
    ///   `def f(x: Int)(y: String)`;
    /// - type arguments, which instantiate the type parameters after the first clause, and what
    ///   follows them, as `"a".f[Int](true)` and `"a".f[Int].get` among the extension methods
    ///   `def f[T](b: Boolean): Option[T]` and `def f[T](using C[T]): Option[T]`.
    pub fn resolve_by_next_clause(
        self,
        t: &mut Typer,
        alts: &[SymbolId],
        proto: usize,
        poly: Option<usize>,
    ) -> Result<SymbolId, Unchosen> {
        let arg_types = self.proto_arg_types(t, proto, &self.members(alts))?;
        let (targs, pt, member) = match poly {
            Some(poly) => {
                let targs = poly_arg_types(t, poly);
                (targs, t.poly_protos[poly].pt, t.poly_protos[poly].member)
            }
            None => (Vec::new(), t.protos[proto].pt, None),
        };

        let mut mapped = Vec::new();
        for &alt in alts.iter().filter(|&&alt| t.u.symbol(alt).owner.is_some()).collect::<Vec<_>>() {
            let tpe = t.u.intern_type(Type::Sym(self.prefix, alt));
            let Some(info) = t.method_info(tpe) else { continue };
            let skipped = Skipped { alt, arg_types: &arg_types, targs: &targs, pt };
            if let Some(info) = skipped.skip_param_clause(t, info, &[])? {
                mapped.push((mapped_alternative(t, alt, info, 1), alt));
            }
        }
        let nested = Resolution { prefix: None, pt, member, tupling: false, ..self };
        match pt {
            Pt::Fun(_) | Pt::PolyFun(_) => choose_mapped(&mapped, |copies| nested.choose(t, copies)),
            _ => choose_mapped(&mapped, |copies| nested.type_applied_alternative(t, copies)),
        }
    }

    /// Chooses the alternative of methods `alts` that the expected type selects with their
    /// leading implicit clauses stripped, as `f(1)` among `def f(x: Int)(using Ord[Int])` and
    /// `def f(x: String)`; an `apply` without a symbol, of a polymorphic function, left out.
    pub fn resolve_without_implicits(self, t: &mut Typer, alts: &[SymbolId]) -> Result<SymbolId, Unchosen> {
        let mapped = self.without_implicits(t, alts);
        let nested = Resolution { prefix: None, tupling: false, ..self };
        choose_mapped(&mapped, |copies| nested.choose(t, copies))
    }

    /// Copies methods `alts` without their leading implicit clauses, an `apply` without a symbol
    /// left out.
    fn without_implicits(self, t: &mut Typer, alts: &[SymbolId]) -> Vec<Mapped> {
        let mut mapped = Vec::new();
        for &alt in alts {
            if t.u.symbol(alt).owner.is_none() {
                continue;
            }
            let tpe = t.u.intern_type(Type::Sym(self.prefix, alt));
            let info = t.method_info(tpe).unwrap_or(tpe);
            let original = t.mapped_alts.get(&alt).map_or(alt, |&(o, _)| o);
            let (info, clauses) = strip_implicit_clauses(t.u, info, original);
            mapped.push((mapped_alternative(t, alt, info, clauses), alt));
        }
        mapped
    }

    /// Pairs the alternatives a call to the arguments of `proto` is resolved among with their
    /// prefix: `alts`, or their copies without leading implicit clauses if one starts with a `using`
    /// clause the call does not pass.
    pub fn applied_members(self, t: &mut Typer, alts: &[SymbolId], proto: usize) -> Vec<Member> {
        let using = |t: &mut Typer| alts.iter().any(|&s| leading_implicit(t.u, s) == Some(true));
        if t.protos[proto].using || !using(t) {
            return self.members(alts);
        }
        self.without_implicits(t, alts).into_iter().map(|(copy, _)| (copy, None)).collect()
    }
}

/// Checks whether method `s` starts with an implicit clause after its type parameters, and
/// whether that is a `using` clause.
pub fn leading_implicit(u: &mut Universe, s: SymbolId) -> Option<bool> {
    let info = u.info(s);
    let info = u.strip_poly(info);
    u.method(info).filter(|m| m.implicit).map(|m| m.contextual)
}

/// Chooses the original of the alternative that `choose` selects among the copies of `mapped`.
fn choose_mapped(
    mapped: &[Mapped],
    choose: impl FnOnce(&[SymbolId]) -> Result<SymbolId, Unchosen>,
) -> Result<SymbolId, Unchosen> {
    let copies: Vec<SymbolId> = mapped.iter().map(|&(c, _)| c).collect();
    let back = |s: SymbolId| mapped.iter().find(|&&(c, _)| c == s).map_or(s, |&(_, a)| a);
    choose(&copies)
        .map(back)
        .map_err(|e| Unchosen { ambiguous: e.ambiguous.map(|a| a.into_iter().map(back).collect()), ..e })
}

/// Strips the leading implicit clauses off type `info` of method `meth`, references to their
/// parameters made wildcards bounded by their types, and counts the clauses stripped (dotty's
/// `stripImplicit` with `resultTypeApprox`).
pub fn strip_implicit_clauses(u: &mut Universe, info: TypeId, meth: SymbolId) -> (TypeId, usize) {
    match *u.ty(info) {
        Type::Method { binder, params, result, implicit: true, .. } => {
            let names: Vec<NameId> = u.params_of(params).iter().map(|&(n, _)| n).collect();
            let wild = u.intern_type(Type::Wildcard(None));
            let wilds = vec![wild; names.len()];
            let mut approx = Vec::new();
            for i in 0..names.len() {
                let p = u.params_of(params)[i].1;
                let p = u.subst(p, binder, &names, &wilds);
                let bounds = u.intern_type(Type::Bounds(p, p));
                approx.push(u.intern_type(Type::Wildcard(Some(bounds))));
            }
            let result = u.subst(result, binder, &names, &approx);
            let result = u.map_type(result, &mut |u, t| match *u.ty(t) {
                Type::Sym(None, s) if u.symbol(s).kind == Kind::Param && u.symbol(s).owner == Some(meth) => {
                    names.iter().position(|&n| u.name(n) == u.symbol(s).name).map(|i| approx[i])
                }
                _ => None,
            });
            let (result, clauses) = strip_implicit_clauses(u, result, meth);
            (result, clauses + 1)
        }
        Type::Poly { binder, params, result } => {
            let (result, clauses) = strip_implicit_clauses(u, result, meth);
            let params = u.params_of(params).to_vec();
            (flattened_poly(u, binder, params, result), clauses)
        }
        _ => (info, 0),
    }
}

/// Makes a copy of alternative `alt` of type `info`, entered nowhere, its default arguments
/// those of the clause of `alt`'s original after the skipped ones and `skipped` more.
pub fn mapped_alternative(t: &mut Typer, alt: SymbolId, info: TypeId, skipped: usize) -> SymbolId {
    let s = t.u.symbol(alt);
    let copy = t.u.define(Symbol {
        name: s.name.clone(),
        kind: s.kind,
        owner: s.owner,
        flags: s.flags,
        target: s.target.clone(),
        is_extern: s.is_extern,
        name_kind: s.name_kind,
        decls: Vec::new(),
        tree: None,
    });
    t.u.unenter(copy);
    t.u.set_info(copy, info);
    let (original, before) = t.mapped_alts.get(&alt).copied().unwrap_or((alt, Some(0)));
    t.mapped_alts.insert(copy, (original, before.map(|b| b + skipped)));
    copy
}

/// Makes a copy of alternative `alt` of type `info`, entered nowhere, that has no default arguments.
pub fn undefaulted_alternative(t: &mut Typer, alt: SymbolId, info: TypeId) -> SymbolId {
    let copy = mapped_alternative(t, alt, info, 0);
    if let Some((_, skipped)) = t.mapped_alts.get_mut(&copy) {
        *skipped = None;
    }
    copy
}
