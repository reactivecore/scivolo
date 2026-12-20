// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! Choosing among the alternatives a name denotes by the shape of an application: values
//! without `apply` dropped, methods by the number of arguments they take (dotty's
//! `narrowBySize` with `sizeFits`), before overload resolution.

use super::applies::ApplyMember;
use super::mapped::leading_implicit;
use super::{NO_SIZE, Resolution, Unchosen, VALUE_APPLY};
use crate::typer::{Pt, Refusal, Typer};
use names::nme;
use tasty::tags::EXTENSION;
use tasty::{Kind, SymbolId, TypeId};

/// Why a method among parameterless alternatives whose results have `apply` methods, as
/// `def f(x: Int)` beside `def f: Int => Int`, is not resolved.
pub const RESULT_APPLY: Refusal = Refusal::gap("overloaded method whose result has an apply method");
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

    /// Chooses the alternative of `syms` that the arguments of `proto` select: a value whose
    /// `apply` methods take them, the only method, else one of the methods (`choose_method`), the
    /// arguments tupled if every method is unary and `tupling` allows it, in a copy of `proto`
    /// kept only if that chooses one (dotty's `tupledDual`).
    fn choose_applied(self, t: &mut Typer, syms: &[SymbolId], proto: usize) -> Result<SymbolId, Unchosen> {
        let (mut methods, mut values) = (Vec::new(), Vec::new());
        for &s in syms {
            t.complete(s);
            if t.u.symbol(s).kind == Kind::Def {
                methods.push(s);
                continue;
            }
            let value = t.ref_type(self.prefix, s);
            if !t.type_members(value, nme::APPLY).is_empty() {
                values.push(s);
            }
        }
        match values[..] {
            [] => {}
            [v] => {
                if let Some(v) = self.applied_value(t, v, &methods, proto)? {
                    return Ok(v);
                }
            }
            _ => return Err(VALUE_APPLY.into()),
        }
        if let [s] = methods[..] {
            return Ok(s);
        }
        if !self.tupling || !values.is_empty() || methods.iter().any(|&s| t.u.symbol(s).flags.has(EXTENSION))
        {
            return self.choose_method(t, methods, &values, proto);
        }

        let dual = t.protos.len();
        t.protos.push(t.protos[proto].clone());
        t.tuple_args_of_unary_alternatives(dual, &methods, self.ctx)?;
        if t.protos[dual].args.len() == t.protos[proto].args.len() {
            return self.choose_method(t, methods, &values, proto);
        }
        let chosen = Resolution { pt: Pt::Fun(dual), ..self }.choose_method(t, methods, &values, dual)?;
        t.protos[proto] = t.protos[dual].clone();
        Ok(chosen)
    }

    /// Chooses the method of `methods`, more than one, that the arguments of `proto` select,
    /// `values` the values with `apply` methods beside them: those with or without leading
    /// implicit clauses as the arguments are a `using` clause or not, then those that may take
    /// as many arguments, resolved by their types.
    fn choose_method(
        self,
        t: &mut Typer,
        mut methods: Vec<SymbolId>,
        values: &[SymbolId],
        proto: usize,
    ) -> Result<SymbolId, Unchosen> {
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

        t.untuple_unless_unary(proto, &methods)?;
        let n = t.protos[proto].args.len();
        let (fitting, mut applies) = self.by_size(t, &methods, n)?;
        if !applies.is_empty()
            && values.is_empty()
            && (self.shapes_exclude(t, &fitting, proto)? || self.applies_alone(t, &fitting, &applies, proto))
        {
            return self.result_apply_alternative(t, &methods, proto);
        }
        if !fitting.is_empty() {
            self.retain_by_shapes(t, &mut applies, proto);
        }
        let chosen = match fitting.as_slice() {
            [s] => *s,
            [] if applies.is_empty() => return Err(NO_SIZE.into()),
            [] if values.is_empty() => return self.result_apply_alternative(t, &methods, proto),
            [] => return Err(RESULT_APPLY.into()),
            _ => self.resolve_overloaded(t, &fitting, proto)?,
        };
        if !applies.is_empty()
            && !self.alone_applicable(t, chosen, &applies, proto)
            && (!self.wins_over_applies(t, chosen, &applies, proto)
                || self.result_fits(t, chosen, proto) == Some(false))
        {
            return Err(RESULT_APPLY.into());
        }
        methods.retain(|&s| {
            let info = t.u.info(s);
            !t.u.param_clauses(info).is_empty()
        });
        self.adapted_by_result(t, chosen, &methods, proto)
    }

    /// Finds the methods of `methods` whose first clause may take `n` arguments, and the `apply`
    /// members that may of the results of parameterless ones, as `def f: Int => Int` (dotty's
    /// `narrowBySize`); refuses methods whose parameter types depend on each other.
    fn by_size(
        self,
        t: &mut Typer,
        methods: &[SymbolId],
        n: usize,
    ) -> Result<(Vec<SymbolId>, Vec<ApplyMember>), Refusal> {
        let mut fitting = Vec::new();
        let mut applies = Vec::new();
        for &s in methods {
            let info = t.u.info(s);
            let Some((_, ps)) = t.u.param_clauses(info).into_iter().next() else {
                applies.extend(self.alternative_applies(t, s, n));
                continue;
            };
            let method = t.u.strip_poly(info);
            let Some(binder) = t.u.method(method).map(|m| m.binder) else { continue };
            let dependent = ps.iter().any(|&p| {
                t.u.any_part(p, &mut |u, part| u.param_ref(part).is_some_and(|(b, _)| b == binder))
            });
            if dependent {
                return Err(DEPENDENT);
            }
            if size_fits(t, s, &ps, n) {
                fitting.push(s);
            }
        }
        Ok((fitting, applies))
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
