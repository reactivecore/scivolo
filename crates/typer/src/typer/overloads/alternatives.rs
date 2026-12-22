// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Choosing among the alternatives a name denotes by the shape of an application: values
//! without `apply` dropped, methods by the number of arguments they take (dotty's
//! `narrowBySize` with `sizeFits`), before overload resolution.

use super::mapped::leading_implicit;
use super::{NO_APPLICABLE, NO_SIZE, Resolution, Unchosen};
use crate::typer::{Pt, Refusal, Typer};
use tasty::tags::EXTENSION;
use tasty::{SymbolId, TypeId};

/// Why alternatives whose parameter types depend on their parameters are not resolved.
pub const DEPENDENT: Refusal = Refusal::gap("overloads with dependent parameters");

impl Resolution {
    /// Chooses the alternative of `syms` that the expected type selects: the only one, the only
    /// extension method of an extension call, or the one chosen by the kind of the expected
    /// type: type arguments, arguments, or none.
    pub fn choose(self, t: &mut Typer, syms: &[SymbolId]) -> Result<SymbolId, Unchosen> {
        if let [s] = syms {
            return Ok(*s);
        }
        if t.is_extension_apply(self.pt) {
            let extensions: Vec<SymbolId> =
                syms.iter().copied().filter(|&s| t.u.symbol(s).flags.has(EXTENSION)).collect();
            if extensions.len() < syms.len() {
                return self.choose(t, &extensions);
            }
        }
        match self.pt {
            Pt::PolyFun(poly) => self.choose_poly(t, syms, poly),
            Pt::Any | Pt::Type(_) | Pt::AnyFunction => Ok(self.parameterless_alternative(t, syms)?),
            Pt::Fun(proto) => self.choose_applied(t, syms, proto),
        }
    }

    /// Chooses the alternative of `syms` that the arguments of `proto` select (`choose_method`),
    /// one that takes none itself by the `apply` members of its value, the arguments tupled if
    /// every alternative is a unary method and `tupling` allows it, in a copy of `proto` kept only
    /// if that chooses one, or the tuple of an infix call untupled if one is not unary (dotty's
    /// `tupledDual` of an overloaded reference, never in the nested `resolveMapped`).
    fn choose_applied(self, t: &mut Typer, syms: &[SymbolId], proto: usize) -> Result<SymbolId, Unchosen> {
        if self.tupling {
            t.untuple_unless_unary(proto, syms)?;
        }
        let by_member = syms.iter().any(|&s| self.applies_by_member(t, s));
        let extension = syms.iter().any(|&s| t.u.symbol(s).flags.has(EXTENSION));
        if !self.tupling || by_member || extension {
            return match self.choose_method(t, syms.to_vec(), proto) {
                Err(e) if by_member && matches!(e.what, NO_APPLICABLE | NO_SIZE) => {
                    self.with_inserted_apply(t, syms).ok_or(e)
                }
                chosen => chosen,
            };
        }

        let dual = t.protos.len();
        t.protos.push(t.protos[proto].clone());
        t.tuple_args_of_unary_alternatives(dual, syms, self.ctx)?;
        if t.protos[dual].args.len() == t.protos[proto].args.len() {
            return self.choose_method(t, syms.to_vec(), proto);
        }
        let chosen = Resolution { pt: Pt::Fun(dual), ..self }.choose_method(t, syms.to_vec(), dual)?;
        t.protos[proto] = t.protos[dual].clone();
        Ok(chosen)
    }

    /// Chooses the alternative of `alts` that the arguments of `proto` select, those that take
    /// none themselves by the `apply` members of their values (`resolve_by_apply_members`).
    fn choose_method(self, t: &mut Typer, alts: Vec<SymbolId>, proto: usize) -> Result<SymbolId, Unchosen> {
        match alts.iter().any(|&s| self.applies_by_member(t, s)) {
            true => self.resolve_by_apply_members(t, &alts, proto),
            false => self.resolve(t, alts, proto),
        }
    }

    /// Chooses the alternative of `methods` that the arguments of `proto` select: those with or
    /// without leading implicit clauses as the arguments are a `using` clause or not, then those
    /// that may take as many arguments, resolved by their types, or another one whose result fits
    /// the expected type; never one without parameters, as `apply` of
    /// `class R { def apply: Int => Int }` (dotty's `resolve` in `resolveOverloaded`).
    pub fn resolve(self, t: &mut Typer, methods: Vec<SymbolId>, proto: usize) -> Result<SymbolId, Unchosen> {
        if t.protos[proto].using {
            let implicit: Vec<SymbolId> =
                methods.iter().copied().filter(|&s| leading_implicit(t.u, s).is_some()).collect();
            if implicit.len() < methods.len() {
                if let [s] = implicit[..]
                    && !takes_count(t, s, t.protos[proto].args.len())
                {
                    return Err(NO_SIZE.into());
                }
                return self.choose(t, &implicit);
            }
        } else if methods.iter().any(|&s| leading_implicit(t.u, s) == Some(true)) {
            return self.resolve_without_implicits(t, &methods);
        }

        let n = t.protos[proto].args.len();
        let chosen = match self.by_size(t, &methods, n)?[..] {
            [] => return Err(NO_SIZE.into()),
            [s] => s,
            ref fitting => self.resolve_overloaded(t, fitting, proto)?,
        };
        self.adapted_by_result(t, chosen, &methods, proto)
    }

    /// Finds the methods of `methods` whose first clause may take `n` arguments (dotty's
    /// `narrowBySize`); refuses several where the parameter types of one depend on each other.
    fn by_size(self, t: &mut Typer, methods: &[SymbolId], n: usize) -> Result<Vec<SymbolId>, Refusal> {
        let mut fitting = Vec::new();
        let mut dependent = false;
        for &s in methods {
            let info = t.u.info(s);
            let Some((_, ps)) = t.u.param_clauses(info).into_iter().next() else { continue };
            if !size_fits(t, s, &ps, n) {
                continue;
            }
            fitting.push(s);
            let method = t.u.strip_poly(info);
            let Some(binder) = t.u.method(method).map(|m| m.binder) else { continue };
            dependent |= ps.iter().any(|&p| {
                t.u.any_part(p, &mut |u, part| u.param_ref(part).is_some_and(|(b, _)| b == binder))
            });
        }
        if dependent && fitting.len() > 1 { Err(DEPENDENT) } else { Ok(fitting) }
    }
}

/// Checks whether the first clause of method `s` may take `n` arguments, as `size_fits`.
fn takes_count(t: &mut Typer, s: SymbolId, n: usize) -> bool {
    let info = t.u.info(s);
    let clause = t.u.param_clauses(info).into_iter().next();
    clause.is_none_or(|(_, ps)| size_fits(t, s, &ps, n))
}

/// Checks whether method `s` of first-clause parameter types `ps` may take `n` arguments,
/// missing ones by default or as an empty vararg (dotty's `sizeFits`).
pub fn size_fits(t: &mut Typer, s: SymbolId, ps: &[TypeId], n: usize) -> bool {
    let varargs = ps.last().is_some_and(|&p| t.repeated_param_elem(p).is_some());
    if ps.len() <= n {
        return ps.len() == n || varargs;
    }
    let defaults = t.default_params(s).iter().filter(|&&d| d).count();
    let necessary = ps.len().saturating_sub(defaults);
    necessary <= n || necessary == n + 1 && varargs
}
