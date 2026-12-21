// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//   compiler/src/dotty/tools/dotc/core/Types.scala
//! Overloaded alternatives resolved as copies of a different type (dotty's `resolveMapped`):
//! the type after their first clause (`skipParamClause`) or without their leading implicit
//! clauses (`stripImplicit`).

use super::{Resolution, Unchosen};
use crate::typer::{Pt, Refusal, Typer};
use names::nme;
use tasty::{Binder, Kind, NameId, Symbol, SymbolId, Type, TypeId, Universe};

/// An alternative's copy, paired with the alternative.
type Mapped = (SymbolId, SymbolId);

impl Resolution {
    /// Chooses the alternative of `alts`, applicable to the arguments of `proto`, that the
    /// arguments of the following clause `next` select, as `f(1)("a")` among
    /// `def f(x: Int)(y: Int)` and `def f(x: Int)(y: String)`.
    pub fn resolve_by_next_clause(
        self,
        t: &mut Typer,
        alts: &[SymbolId],
        (proto, next): (usize, usize),
    ) -> Result<SymbolId, Unchosen> {
        let arg_types = self.proto_arg_types(t, proto, &self.members(alts))?;
        let mut mapped = Vec::new();
        for &alt in alts.iter().filter(|&&alt| t.u.symbol(alt).owner.is_some()).collect::<Vec<_>>() {
            let tpe = t.u.intern_type(Type::Sym(self.prefix, alt));
            let Some(info) = t.method_info(tpe) else { continue };
            if let Some(info) = skip_param_clause(t, info, &arg_types, &[])? {
                mapped.push((mapped_alternative(t, alt, info, 1), alt));
            }
        }
        choose_mapped(t, &mapped, Resolution { prefix: None, pt: Pt::Fun(next), ..self })
    }

    /// Chooses the alternative of methods `alts` that the expected type selects with their
    /// leading implicit clauses stripped, as `f(1)` among `def f(x: Int)(using Ord[Int])` and
    /// `def f(x: String)`; an `apply` without a symbol, of a polymorphic function, left out.
    pub fn resolve_without_implicits(self, t: &mut Typer, alts: &[SymbolId]) -> Result<SymbolId, Unchosen> {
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
        choose_mapped(t, &mapped, Resolution { prefix: None, ..self })
    }
}

/// Checks whether method `s` starts with an implicit clause after its type parameters, and
/// whether that is a `using` clause.
pub fn leading_implicit(u: &mut Universe, s: SymbolId) -> Option<bool> {
    let info = u.info(s);
    let info = u.strip_poly(info);
    u.method(info).filter(|m| m.implicit).map(|m| m.contextual)
}

/// Chooses the original of the alternative of copies `mapped` that `nested` selects.
fn choose_mapped(t: &mut Typer, mapped: &[Mapped], nested: Resolution) -> Result<SymbolId, Unchosen> {
    let copies: Vec<SymbolId> = mapped.iter().map(|&(c, _)| c).collect();
    let back = |s: SymbolId| mapped.iter().find(|&&(c, _)| c == s).map_or(s, |&(_, a)| a);
    let chosen = Resolution { tupling: false, ..nested }.choose(t, &copies);
    chosen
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

/// The type parameters of the polymorphic types around a method type, by binder.
type TypeParams = [(Binder, Vec<(NameId, TypeId)>)];

/// Gives method type `info` after its first parameter clause applied to arguments of types
/// `arg_types`, under its type parameters and those of `outer`: a method, or a value with `apply`
/// members, as `ByRole[A]` for `def apply(c: Color): ByRole[A]`, the upper bound of one whose type
/// is a type parameter; none if `info` is no method or that type is a value of a class without
/// `apply` members.
fn skip_param_clause(
    t: &mut Typer,
    info: TypeId,
    arg_types: &[TypeId],
    outer: &TypeParams,
) -> Result<Option<TypeId>, Refusal> {
    match *t.u.ty(info) {
        Type::Poly { binder, params, result } => {
            let params = t.u.params_of(params).to_vec();
            let scope: Vec<_> = outer.iter().cloned().chain([(binder, params.clone())]).collect();
            let Some(rt) = skip_param_clause(t, result, arg_types, &scope)? else { return Ok(None) };
            Ok(Some(flattened_poly(t.u, binder, params, rt)))
        }
        Type::Method { binder, params, result, .. } => {
            let names: Vec<NameId> = t.u.params_of(params).iter().map(|&(n, _)| n).collect();
            let result = t.u.subst(result, binder, &names, arg_types);
            if matches!(t.u.ty(result), Type::Method { .. } | Type::Poly { .. }) {
                return Ok(Some(result));
            }
            let result = upper_bound(t.u, result, outer);
            match t.u.class_symbol(result) {
                _ if !t.type_members(result, nme::APPLY).is_empty() => Ok(Some(result)),
                Some(_) => Ok(None),
                None => Err(Refusal::gap("ambiguous overload resolved by an apply method of a later clause")),
            }
        }
        _ => Ok(None),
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
fn flattened_poly(u: &mut Universe, binder: Binder, params: Vec<(NameId, TypeId)>, result: TypeId) -> TypeId {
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
    let (original, before) = t.mapped_alts.get(&alt).copied().unwrap_or((alt, 0));
    t.mapped_alts.insert(copy, (original, before + skipped));
    copy
}
