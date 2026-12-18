// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Overloads among methods and a value with `apply` methods (dotty's `resolveOverloaded` with
//! `applyMembers` and `retract`).

use super::alternatives::size_fits;
use super::applicability::{ArgMatch, applicable, param_types};
use super::by_result::ParamRefs;
use super::mapped::leading_implicit;
use super::named::applicable_to_proto;
use super::resolve::result_is_method;
use super::shapes::unknown_param_function;
use super::specific::compare_owner;
use super::{AMBIGUOUS, Member, Resolution, Unchosen, VALUE_APPLY};
use crate::ctx::Ctx;
use crate::typer::{Pt, Refusal, Typer};
use names::nme;
use std::cmp::Ordering;
use syntax::ast::Tree;
use tasty::{Kind, SymbolId, TypeId};

impl Resolution {
    /// Chooses among `methods` and value `value`, whose `apply` methods stand for it, the
    /// alternative the arguments of `proto` select, as `f(1)` among `def f(s: String)` and
    /// `val f: Int => Int`: the only one taking as many arguments, as `f(x => x)` among
    /// `def f(a: Int, b: Int)` and `val f: (Int => Int) => Int`, else the most specific of those
    /// taking their types; `None` if no `apply` method takes them, leaving the choice to the
    /// methods; `AMBIGUOUS` with the tied alternatives, `value` for its `apply` methods, if
    /// several are equally specific.
    pub fn applied_value(
        self,
        t: &mut Typer,
        value: SymbolId,
        methods: &[SymbolId],
        proto: usize,
    ) -> Result<Option<SymbolId>, Unchosen> {
        let (args, ctx) = (t.protos[proto].args.clone(), t.protos[proto].ctx);
        if t.protos[proto].using || methods.iter().any(|&m| leading_implicit(t.u, m).is_some()) {
            return Err(VALUE_APPLY.into());
        }

        let vt = t.ref_type(self.prefix, value);
        let applies: Vec<SymbolId> =
            t.type_members(vt, nme::APPLY).into_iter().filter(|&s| t.u.symbol(s).kind == Kind::Def).collect();
        let alts: Vec<Member> =
            methods.iter().map(|&m| (m, self.prefix)).chain(applies.iter().map(|&a| (a, Some(vt)))).collect();
        let sized: Vec<Member> =
            alts.iter().copied().filter(|&(alt, _)| takes_count(t, alt, args.len())).collect();
        if let [only] = sized[..] {
            return self.retracted(t, only, (value, vt), &alts, proto);
        }

        if args.iter().any(|&a| matches!(t.ast.tree(a), Tree::NamedArg { .. })) {
            return Err(VALUE_APPLY.into());
        }
        if args.iter().any(|&a| unknown_param_function(t, a).is_some()) {
            return match self.narrow_by_shapes(t, &sized, proto, false)?[..] {
                [only] => self.retracted(t, only, (value, vt), &alts, proto),
                _ => Err(VALUE_APPLY.into()),
            };
        }
        let arg_types = self.proto_arg_types(t, proto, &alts)?;
        let mut fitting = Vec::new();
        for &(alt, pre) in &alts {
            let fits =
                applicable_to_proto(t, alt, pre, (proto, &arg_types), false, ArgMatch::CompatibleCap, ctx);
            if fits.ok_or(VALUE_APPLY)? {
                fitting.push((alt, pre));
            }
        }
        if !fitting.iter().any(|&(_, pre)| pre == Some(vt)) {
            return if fitting.is_empty() { Err(VALUE_APPLY.into()) } else { Ok(None) };
        }

        let best = match most_specific(t, &fitting, ctx)? {
            Some(best) => best,
            None => {
                let deeper = self.fitting_result(t, (&alts, &fitting), proto)?;
                match deeper[..] {
                    [only] => only,
                    [] => return Err(VALUE_APPLY.into()),
                    _ => most_specific(t, &deeper, ctx)?.ok_or_else(|| ambiguity(&deeper, (value, vt)))?,
                }
            }
        };
        self.retracted(t, best, (value, vt), &alts, proto)
    }

    /// Gives the alternative of `alts` that `chosen` adapted by the result of `proto` stands for:
    /// a method itself, an `apply` member of `vt` the value `value` (dotty's `retract`).
    fn retracted(
        self,
        t: &mut Typer,
        chosen: Member,
        (value, vt): (SymbolId, TypeId),
        alts: &[Member],
        proto: usize,
    ) -> Result<Option<SymbolId>, Unchosen> {
        match self.adapted_member(t, chosen, alts, proto)? {
            (_, pre) if pre == Some(vt) => Ok(Some(value)),
            (m, _) => Ok(Some(m)),
        }
    }

    /// Gives `chosen`, or if its result does not conform to the expected result type of `proto`,
    /// the only other alternative of `alts` whose result does (dotty's `adaptByResult`); refuses
    /// several.
    fn adapted_member(
        self,
        t: &mut Typer,
        chosen: Member,
        alts: &[Member],
        proto: usize,
    ) -> Result<Member, Refusal> {
        let (Pt::Type(pt), ctx) = (t.protos[proto].pt, t.protos[proto].ctx) else { return Ok(chosen) };
        let fits = |t: &mut Typer, (alt, prefix): Member| {
            let r =
                Resolution { prefix, ..self }.result_conforms(t, alt, pt, (true, ctx), ParamRefs::Skolems);
            r.ok_or(VALUE_APPLY)
        };
        if fits(t, chosen)? {
            return Ok(chosen);
        }
        let mut conforming = Vec::new();
        for &alt in alts.iter().filter(|&&a| a != chosen) {
            if fits(t, alt)? {
                conforming.push(alt);
            }
        }
        match conforming[..] {
            [] => Ok(chosen),
            [alt] => Ok(alt),
            _ => Err(VALUE_APPLY),
        }
    }

    /// Keeps the alternatives of `fitting`, of `alts`, whose results conform to the expected
    /// result type of `proto` (dotty's `deepenProto`), all of them if none is expected; refuses if
    /// some of `alts` have default arguments or curried results, which dotty prefers the others
    /// to first.
    fn fitting_result(
        self,
        t: &mut Typer,
        (alts, fitting): (&[Member], &[Member]),
        proto: usize,
    ) -> Result<Vec<Member>, Refusal> {
        if alts.iter().any(|&(alt, _)| t.has_defaults(alt) || result_is_method(&mut t.types(), alt)) {
            return Err(VALUE_APPLY);
        }
        let ctx = t.protos[proto].ctx;
        let pt = match t.protos[proto].pt {
            Pt::Type(pt) => pt,
            Pt::Any => return Ok(fitting.to_vec()),
            _ => return Err(VALUE_APPLY),
        };
        let mut kept = Vec::new();
        for &(alt, prefix) in fitting {
            let fits =
                Resolution { prefix, ..self }.result_conforms(t, alt, pt, (false, ctx), ParamRefs::TypeVars);
            if fits.ok_or(VALUE_APPLY)? {
                kept.push((alt, prefix));
            }
        }
        Ok(kept)
    }
}

/// Checks whether method `alt` may take `n` arguments, one without parameters none (dotty's
/// `sizeFits`).
fn takes_count(t: &mut Typer, alt: SymbolId, n: usize) -> bool {
    let info = t.u.info(alt);
    match t.u.param_clauses(info).into_iter().next() {
        Some((_, ps)) => size_fits(t, alt, &ps, n),
        None => n == 0,
    }
}

/// Makes the error of the equally specific alternatives `tied`, an `apply` member of `vt` shown as
/// the value `value`.
fn ambiguity(tied: &[Member], (value, vt): (SymbolId, TypeId)) -> Unchosen {
    let mut alts: Vec<SymbolId> =
        tied.iter().map(|&(alt, pre)| if pre == Some(vt) { value } else { alt }).collect();
    alts.dedup();
    Unchosen { what: AMBIGUOUS, ambiguous: Some(alts) }
}

/// Finds the alternative of `fitting` preferred over each other one.
fn most_specific(t: &mut Typer, fitting: &[Member], ctx: Ctx) -> Result<Option<Member>, Refusal> {
    let mut best = None;
    for &a in fitting {
        let mut beats_all = true;
        for &b in fitting.iter().filter(|&&b| b != a) {
            beats_all &= compare(t, a, b, ctx)? == Ordering::Greater;
        }
        if beats_all {
            best = Some(a);
        }
    }
    Ok(best)
}

/// Compares methods `a` and `b` by their owners, a subclass or an object whose companion class
/// is one winning, and by their parameter types (dotty's `compareWithTypes`).
fn compare(t: &mut Typer, a: Member, b: Member, ctx: Ctx) -> Result<Ordering, Refusal> {
    let owner = compare_owner(t, a.0, b.0);
    let (wins_a, wins_b) = (as_good(t, a, b, ctx)?, as_good(t, b, a, ctx)?);
    Ok(match owner {
        Ordering::Greater if wins_a || !wins_b => Ordering::Greater,
        Ordering::Less if wins_b || !wins_a => Ordering::Less,
        Ordering::Equal => wins_a.cmp(&wins_b),
        _ => Ordering::Equal,
    })
}

/// Checks whether method `a` is as good as `b` (dotty's `isAsGood` of methods): `b` takes the
/// parameter types of `a`.
fn as_good(t: &mut Typer, (a, pa): Member, (b, pb): Member, ctx: Ctx) -> Result<bool, Refusal> {
    let Some((formals, false)) = param_types(t, a, pa, false) else { return Err(VALUE_APPLY) };
    applicable(t, b, pb, &formals, false, ArgMatch::Compatible, ctx).ok_or(VALUE_APPLY)
}
