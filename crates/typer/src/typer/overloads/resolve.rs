// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! Choosing among overloaded alternatives by their arguments (dotty's `resolveOverloaded`,
//! `compare`).

use super::by_result::ParamRefs;
use super::named::applicable_to_proto;
use super::specific::compare_owner;
use super::{AMBIGUOUS, ArgMatch, NO_APPLICABLE, Resolution, UNDECIDED, Unchosen, applicability};
use crate::ctx::Ctx;
use crate::typer::type_ops::TypeOps;
use crate::typer::{Pt, Refusal, Typer};
use std::cmp::Ordering;
use tasty::{SymbolId, Type, TypeId};

impl Resolution {
    /// Chooses the alternative of `alts` that the arguments of `proto` select: of those they
    /// apply to without implicit conversions, else of those they apply to with them, the most
    /// specific one; a tie is broken by the next argument clause, by the alternatives without
    /// default arguments, then by the expected result type, else the application is ambiguous
    /// (dotty's `resolveOverloaded1`).
    pub fn resolve_overloaded(
        self,
        t: &mut Typer,
        alts: &[SymbolId],
        proto: usize,
    ) -> Result<SymbolId, Unchosen> {
        let ctx = t.protos[proto].ctx;
        let (applicable, views) = self.applicable_alts(t, alts, proto, ctx)?;

        let Some((&first, rest)) = applicable.split_first() else {
            return Err(NO_APPLICABLE.into());
        };
        let mut best = first;
        for &alt in rest {
            if self.compare_alts(t, (alt, best), views, ctx).ok_or(UNDECIDED)? > 0 {
                best = alt;
            }
        }
        let mut tied = false;
        for &alt in applicable.iter().filter(|&&a| a != best) {
            tied |= self.compare_alts(t, (best, alt), views, ctx).ok_or(UNDECIDED)? <= 0;
        }

        match tied {
            false => Ok(best),
            true => self.break_tie(t, alts, applicable, proto),
        }
    }

    /// Finds the alternatives of `alts` the arguments of `proto` apply to, first without
    /// implicit conversions, then with them, and whether conversions were tried; refused for an
    /// argument type with cyclic aliases (where dotty's `unusableForInference` overflows).
    fn applicable_alts(
        self,
        t: &mut Typer,
        alts: &[SymbolId],
        proto: usize,
        ctx: Ctx,
    ) -> Result<(Vec<SymbolId>, bool), Refusal> {
        let mut views = false;
        for phase in [false, true] {
            views = phase;
            let narrowed = self.narrow_by_shapes(t, &self.members(alts), proto, views)?;
            let narrowed: Vec<SymbolId> = narrowed.into_iter().map(|(alt, _)| alt).collect();
            if narrowed.len() < 2 {
                if narrowed.is_empty() {
                    continue;
                }
                return Ok((narrowed, views));
            }

            let arg_types = self.proto_arg_types(t, proto, &self.members(&narrowed))?;
            for &a in &arg_types {
                let a = t.u.widen(a);
                t.u.acyclic_aliases(a)?;
            }

            let mut applicable = Vec::new();
            for &alt in &narrowed {
                let info = t.u.info(alt);
                t.complete_named_type_members(info, info);
                let seen = t.u.intern_type(Type::Sym(self.prefix, alt));
                if let Some(seen) = t.method_info(seen) {
                    t.complete_named_type_members(seen, seen);
                }
                let cap = ArgMatch::CompatibleCap;
                let fits = applicable_to_proto(t, alt, self.prefix, (proto, &arg_types), views, cap, ctx);
                let fits = match fits {
                    Some(true) if t.protos[proto].deep => Some(self.result_expected(t, alt, proto, views)?),
                    _ => fits,
                };
                match fits {
                    Some(true) => applicable.push(alt),
                    Some(false) => {}
                    None => return Err(UNDECIDED),
                }
            }
            if !applicable.is_empty() {
                return Ok((applicable, views));
            }
        }
        Ok((Vec::new(), views))
    }

    /// Checks whether the result of `alt` may be what the call to `proto` is expected to give: a
    /// value of its expected type, or one with the member selected of the call, as `by` of
    /// `O.a(d).by` (dotty's `deepenProto`).
    fn result_expected(
        self,
        t: &mut Typer,
        alt: SymbolId,
        proto: usize,
        views: bool,
    ) -> Result<bool, Refusal> {
        let ctx = t.protos[proto].ctx;
        if let Some(member) = t.protos[proto].member {
            return self.result_has_member(t, alt, member, views);
        }
        let Pt::Type(pt) = t.protos[proto].pt else { return Ok(true) };
        Ok(self.result_conforms(t, alt, pt, (views, ctx), ParamRefs::TypeVars) != Some(false))
    }

    /// Chooses among the equally specific alternatives `applicable` of `alts`: by the arguments
    /// of the next clause, also after type arguments as `ff(c)[Int]()` (refused for alternatives
    /// with type parameters before that clause), then among `alts` by the only one whose result is
    /// no method or the only one without default arguments, then with the expected result type or
    /// the member selected of the result taken into account (dotty's `deepenProto`).
    fn break_tie(
        self,
        t: &mut Typer,
        alts: &[SymbolId],
        applicable: Vec<SymbolId>,
        proto: usize,
    ) -> Result<SymbolId, Unchosen> {
        match t.protos[proto].pt {
            Pt::Fun(next) => return self.resolve_by_next_clause(t, &applicable, (proto, next)),
            Pt::PolyFun(poly) => {
                let top_poly = applicable.iter().any(|&a| {
                    let info = t.u.info(a);
                    t.u.poly(info).is_some()
                });
                return match t.poly_protos[poly].pt {
                    Pt::Fun(next) if !top_poly => self.resolve_by_next_clause(t, &applicable, (proto, next)),
                    _ => Err(Refusal::gap("ambiguous overload resolved by further arguments").into()),
                };
            }
            _ => {}
        }

        for preferred in [false, true] {
            let kept: Vec<SymbolId> = alts
                .iter()
                .copied()
                .filter(
                    |&a| if preferred { !t.has_defaults(a) } else { !result_is_method(&mut t.types(), a) },
                )
                .collect();
            if let [only] = kept[..] {
                return Ok(only);
            }
            if kept.len() > 1 && kept.len() < alts.len() {
                return self.resolve_overloaded(t, &kept, proto);
            }
        }

        let deepens = matches!(t.protos[proto].pt, Pt::Type(_)) || t.protos[proto].member.is_some();
        if deepens && !t.protos[proto].deep {
            t.protos[proto].deep = true;
            let deeper = self.resolve_overloaded(t, alts, proto);
            t.protos[proto].deep = false;
            return deeper;
        }
        Err(Unchosen { what: AMBIGUOUS, ambiguous: Some(applicable) })
    }

    /// Compares alternatives `a` and `b` (dotty's `compare`), an extension method never as good
    /// as another method: 1 if `a` is better, -1 if `b` is, 0 if neither; `None` if undecided.
    fn compare_alts(self, t: &mut Typer, (a, b): (SymbolId, SymbolId), views: bool, ctx: Ctx) -> Option<i32> {
        let owner = compare_owner(t, a, b);
        let (pa, va) = applicability::rigid_param_types(t, a, self.prefix)?;
        let (pb, vb) = applicability::rigid_param_types(t, b, self.prefix)?;
        let ext = |t: &Typer, s: SymbolId| t.u.symbol(s).flags.has(tasty::tags::EXTENSION);
        let (ea, eb) = (ext(t, a), ext(t, b));
        let takes = |t: &mut Typer, alt, args: &[TypeId]| {
            applicability::applicable(t, alt, self.prefix, args, views, ArgMatch::Compatible, ctx)
        };
        let wins_a = pa.is_empty() || (!va || vb) && (!ea || eb) && takes(t, b, &pa)?;
        let wins_b = pb.is_empty() || (!vb || va) && (!eb || ea) && takes(t, a, &pb)?;
        Some(match owner {
            Ordering::Greater => i32::from(wins_a || !wins_b),
            Ordering::Less => -i32::from(wins_b || !wins_a),
            Ordering::Equal => i32::from(wins_a && !wins_b) - i32::from(wins_b && !wins_a),
        })
    }
}

impl Typer<'_> {
    /// Compares members `a` and `b` of `prefix` as overloading resolution does in `ctx` (dotty's
    /// `compare`): 1 if `a` is better, -1 if `b` is, 0 if neither; `None` if undecided.
    pub fn compare_members(&mut self, prefix: TypeId, (a, b): (SymbolId, SymbolId), ctx: Ctx) -> Option<i32> {
        let resolution = Resolution { prefix: Some(prefix), pt: Pt::Any, ctx, member: None, tupling: true };
        resolution.compare_alts(self, (a, b), true, ctx)
    }
}

/// Checks whether the first parameter clause of method `s` is followed by another that is not
/// implicit, past type parameters (dotty's `resultIsMethod` with `stripInferrable`), as
/// `def f(x: Int)(y: Int)` or `def f(x: Int)[T](y: T)`.
pub fn result_is_method(types: &mut TypeOps, s: SymbolId) -> bool {
    let info = types.u.info(s);
    let info = types.u.strip_poly(info);
    let Some(mut result) = types.u.method(info).map(|m| m.result) else { return false };
    loop {
        match *types.u.ty(result) {
            Type::Method { result: r, implicit: true, .. } | Type::Poly { result: r, .. } => result = r,
            Type::Method { .. } => return true,
            _ => return false,
        }
    }
}
