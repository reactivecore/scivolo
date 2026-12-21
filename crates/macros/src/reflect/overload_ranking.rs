// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The alternative `Select.overloaded` takes (dotty's `resolveOverloaded` and `compare`).

use super::{Fallible, unsupported};
use crate::host::Host;
use tasty::{SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree as T};

/// An overloaded method with its parameter types, by-name ones as their results.
struct Alternative {
    symbol: SymbolId,
    params: Vec<TypeId>,
    /// Whether the last parameter is repeated, its type in `params` that of an element.
    repeated: bool,
}

impl Host {
    /// Finds the alternative of `members` with as many type parameters as `targs`, applicable to
    /// `terms`, its result conforming to `to`, and better than the others; refused if there is none,
    /// or if it takes a wider number than an argument is, as a `Long` for `1`, or repeated arguments.
    pub fn most_specific(
        &mut self,
        qual: TNodeId,
        members: &[SymbolId],
        (targs, terms): (&[TypeId], &[TNodeId]),
        to: Option<TypeId>,
    ) -> Fallible<SymbolId> {
        if terms.iter().any(|&t| matches!(self.tpd.tree(t), T::NamedArg { .. })) {
            return unsupported("Select.overloaded of overloaded alternatives with named arguments");
        }
        let arg_types: Vec<TypeId> = terms.iter().map(|&t| self.tpd.tpe(t)).collect();
        let mut applicable = Vec::new();
        for &m in members {
            let info = self.u.info(m);
            if self.u.poly(info).map_or(0, |p| p.params.len()) != targs.len() {
                continue;
            }
            let Ok(fun) = self.selected(qual, m, targs) else { continue };
            let Some(alternative) = self.alternative(m, fun) else { continue };
            let fits = match to {
                Some(to) => self.result_conforms(fun, to)?,
                None => true,
            };
            if fits && self.is_applicable(&alternative, &arg_types) {
                applicable.push(alternative);
            }
        }

        let best = (0..applicable.len()).find(|&i| {
            (0..applicable.len()).all(|j| i == j || self.is_better(&applicable[i], &applicable[j]))
        });
        let Some(best) = best.map(|i| &applicable[i]) else {
            return unsupported("Select.overloaded without one most specific applicable alternative");
        };
        if best.repeated && !self.passes_sequence(&arg_types) {
            return unsupported("Select.overloaded of an overloaded alternative with repeated arguments");
        }
        if !best.repeated && !arg_types.iter().zip(&best.params).all(|(&a, &p)| self.u.is_subtype(a, p)) {
            return unsupported("Select.overloaded of an overloaded alternative that takes a wider number");
        }
        Ok(best.symbol)
    }

    /// Determines whether alternative `a` is better than `b`: by a point for being as good and one
    /// for a class that derives from the other's, where one point each is a draw (dotty's
    /// `compareWithTypes`).
    fn is_better(&mut self, a: &Alternative, b: &Alternative) -> bool {
        let (wins, loses) = (self.is_as_good(a, b), self.is_as_good(b, a));

        let (Some(x), Some(y)) = (self.u.symbol(a.symbol).owner, self.u.symbol(b.symbol).owner) else {
            return wins && !loses;
        };
        if x != y && self.u.derives_from(x, y) {
            return wins || !loses;
        }
        wins && !loses && (x == y || !self.u.derives_from(y, x))
    }

    /// Determines whether `b` is applicable to the parameters of `a`, repeated ones only if it has
    /// some itself (dotty's `isAsGood`).
    fn is_as_good(&mut self, a: &Alternative, b: &Alternative) -> bool {
        (!a.repeated || b.repeated) && self.is_applicable(b, &a.params)
    }

    /// Determines whether `alternative` is applicable to arguments of types `args`, also to a
    /// sequence `xs*` as its repeated ones.
    fn is_applicable(&mut self, alternative: &Alternative, args: &[TypeId]) -> bool {
        let params = &alternative.params;
        let single = params.len() - usize::from(alternative.repeated);
        if args.len() < single || !alternative.repeated && args.len() > single {
            return false;
        }
        args.iter().enumerate().all(|(i, &arg)| {
            let last = alternative.repeated && i + 1 == params.len() && i + 1 == args.len();
            let sequence = if last { self.u.repeated_elem(arg) } else { None };
            self.is_compatible(sequence.unwrap_or(arg), params[i.min(params.len() - 1)])
        })
    }

    /// Determines whether `a` is a subtype of `b` or a narrower number (dotty's `isCompatible`
    /// without implicit conversions).
    fn is_compatible(&mut self, a: TypeId, b: TypeId) -> bool {
        self.u.is_subtype(a, b) || typer::widens_to(&mut self.u, a, b)
    }

    /// Determines whether the last of the arguments of types `args` is a sequence `xs*`.
    fn passes_sequence(&mut self, args: &[TypeId]) -> bool {
        args.last().is_some_and(|&a| self.u.repeated_elem(a).is_some())
    }

    /// Makes the alternative of method `symbol` selected as `fun`, if it has an explicit clause and
    /// no implicit one after it.
    fn alternative(&mut self, symbol: SymbolId, fun: TNodeId) -> Option<Alternative> {
        let tpe = self.tpd.tpe(fun);
        let info = self.u.widen(tpe);
        let types = self.u.types();
        let Type::Method { params, result, implicit: false, .. } = *types.get(info) else { return None };
        if matches!(types.get(result), Type::Method { implicit: true, .. }) {
            return None;
        }
        let by_value = |p: TypeId| match *types.get(p) {
            Type::ByName(r) => r,
            _ => p,
        };
        let mut params: Vec<TypeId> = types.params_of(params).iter().map(|&(_, p)| by_value(p)).collect();

        let elem = params.last().and_then(|&p| self.u.repeated_elem(p));
        if let (Some(elem), Some(last)) = (elem, params.last_mut()) {
            *last = elem;
        }
        Some(Alternative { symbol, params, repeated: elem.is_some() })
    }

    /// Whether the result of the first clause of the method type of `fun`, a method as its
    /// function type, conforms to `to` (dotty's `resultConforms` with `normalize`).
    fn result_conforms(&mut self, fun: TNodeId, to: TypeId) -> Fallible<bool> {
        let tpe = self.tpd.tpe(fun);
        let info = self.u.widen(tpe);
        let Some(result) = self.u.method(info).map(|m| m.result) else { return Ok(false) };
        let normalized = self.function_type(result)?;
        Ok(self.u.is_subtype(normalized, to))
    }
}
