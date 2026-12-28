// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//   compiler/src/dotty/tools/dotc/typer/ProtoTypes.scala
//! The overloaded methods `Select.overloaded` chooses from, with what the choice looks at.

use super::Fallible;
use crate::host::Host;
use tasty::tags::HASDEFAULT;
use tasty::{Kind, SymbolId, Type, TypeId};
use typer::tpd::TNodeId;

/// An overloaded method with its parameter types, by-name ones as their results.
pub struct Alternative {
    pub symbol: SymbolId,
    pub names: Vec<String>,
    pub params: Vec<TypeId>,
    /// Whether each parameter has a default argument.
    pub defaults: Vec<bool>,
    /// Whether the last parameter is repeated, its type in `params` that of an element.
    pub repeated: bool,
    /// Whether another explicit clause follows the first.
    pub curried: bool,
}

impl Host {
    /// Makes the alternative of method `symbol` selected as `fun`, if it has an explicit clause and
    /// no implicit one after it.
    pub fn alternative(&mut self, symbol: SymbolId, fun: TNodeId) -> Fallible<Option<Alternative>> {
        let tpe = self.tpd.tpe(fun);
        let info = self.u.widen(tpe);
        let types = self.u.types();
        let Type::Method { params, result, implicit: false, .. } = *types.get(info) else { return Ok(None) };
        let curried = match types.get(result) {
            Type::Method { implicit, .. } if *implicit => return Ok(None),
            next => matches!(next, Type::Method { .. }),
        };
        let by_value = |p: TypeId| match *types.get(p) {
            Type::ByName(r) => r,
            _ => p,
        };
        let params = types.params_of(params).to_vec();
        let names = params.iter().map(|&(n, _)| self.u.name(n).to_owned()).collect();
        let mut params: Vec<TypeId> = params.iter().map(|&(_, p)| by_value(p)).collect();

        let elem = params.last().and_then(|&p| self.u.repeated_elem(p));
        if let (Some(elem), Some(last)) = (elem, params.last_mut()) {
            *last = elem;
        }
        let defaults = self.default_params(symbol, params.len())?;
        Ok(Some(Alternative { symbol, names, params, defaults, repeated: elem.is_some(), curried }))
    }

    /// Determines for each of the first `count` parameters of method `m` whether `m` or a method it
    /// overrides gives it a default argument (dotty's `findDefaultGetter`).
    fn default_params(&mut self, m: SymbolId, count: usize) -> Fallible<Vec<bool>> {
        let mut defaults = vec![false; count];
        for declaring in [vec![m], self.all_overridden_symbols(m)?].concat() {
            let params = self.u.symbol(declaring).decls.iter().map(|&p| self.u.symbol(p));
            let params = params.filter(|p| p.kind == Kind::Param);
            for (default, param) in defaults.iter_mut().zip(params) {
                *default |= param.flags.has(HASDEFAULT);
            }
        }
        Ok(defaults)
    }

    /// Determines whether the result of the first clause of the method type of `fun`, a method as its
    /// function type, conforms to `to` (dotty's `resultConforms` with `normalize`).
    pub fn result_conforms(&mut self, fun: TNodeId, to: TypeId) -> Fallible<bool> {
        let tpe = self.tpd.tpe(fun);
        let info = self.u.widen(tpe);
        let Some(result) = self.u.method(info).map(|m| m.result) else { return Ok(false) };
        let normalized = self.function_type(result)?;
        Ok(self.u.is_subtype(normalized, to))
    }
}
