// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! The application `Select.overloaded` builds (dotty's `ApplyTo`): named arguments put in
//! parameter order, missing ones the default getters' results.

use super::{Fallible, Refusal, unsupported};
use crate::host::Host;
use tasty::{SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree as T};

impl Host {
    /// `qual.m[targs](terms)`.
    pub fn applied_with_defaults(
        &mut self,
        qual: TNodeId,
        m: SymbolId,
        targs: &[TypeId],
        terms: &[TNodeId],
    ) -> Fallible<TNodeId> {
        let fun = self.selected(qual, m, targs)?;
        let info = self.u.widen(self.tpd.tpe(fun));
        let Type::Method { params, .. } = *self.u.ty(info) else {
            return Ok(self.reflect().apply(fun, terms)?);
        };
        let names: Vec<String> =
            self.u.params_of(params).iter().map(|&(n, _)| self.u.name(n).to_owned()).collect();
        let named = |h: &Host, t: TNodeId| matches!(h.tpd.tree(t), T::NamedArg { .. });
        if terms.len() == names.len() && !terms.iter().any(|&t| named(self, t)) {
            return Ok(self.reflect().apply(fun, terms)?);
        }
        let ordered = self.ordered(&names, terms)?;
        let complex = self.has_defaults(qual, m, info);
        let (mut qual, mut defs) = (qual, Vec::new());
        let lifted_fun = ordered.contains(&None);
        if lifted_fun {
            qual = self.lifted_prefix(qual, &mut defs, complex)?;
        }
        let (mut typed, mut safe) = (Vec::new(), true);
        for (i, o) in ordered.iter().enumerate() {
            typed.push(match *o {
                Some(t) => {
                    safe &= self.pure(|p| p.is_pure_expr(t));
                    t
                }
                None => self.default_arg(qual, m, i, targs)?,
            });
        }
        let given = ordered.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
        let in_order =
            given == terms.len() && ordered[..given].iter().zip(terms).all(|(o, &t)| *o == Some(t));
        if !in_order && !safe {
            if !lifted_fun {
                qual = self.lifted_prefix(qual, &mut defs, complex)?;
            }
            let mut arg_defs = Vec::new();
            for (i, (arg, name)) in typed.iter_mut().zip(&names).enumerate() {
                if !self.is_lifted_param(self.u.params_of(params)[i].1) {
                    continue;
                }
                let prefix = if name.contains('$') { "" } else { name.as_str() };
                let mut own = Vec::new();
                *arg = self.lifted_arg(*arg, prefix, complex, &mut own)?;
                arg_defs.extend(own.into_iter().map(|d| (i, d)));
            }
            let position = |i: usize| ordered[i].and_then(|a| terms.iter().position(|&t| t == a));
            arg_defs.sort_by_key(|&(i, _)| position(i).unwrap_or(terms.len()));
            defs.extend(arg_defs.into_iter().map(|(_, d)| d));
        }
        let fun = self.selected(qual, m, targs)?;
        let app = self.reflect().apply(fun, &typed)?;
        match defs.is_empty() {
            true => Ok(app),
            false => Ok(self.reflect().block(&defs, app)?),
        }
    }

    /// `terms` by parameter `names`, `None` where a parameter has no argument.
    fn ordered(&mut self, names: &[String], terms: &[TNodeId]) -> Fallible<Vec<Option<TNodeId>>> {
        let mut ordered = vec![None; names.len()];
        let mut seen_named = false;
        for (i, &t) in terms.iter().enumerate() {
            let at = match *self.tpd.tree(t) {
                T::NamedArg { name, .. } => {
                    seen_named = true;
                    let text = self.names.text(name.name);
                    names
                        .iter()
                        .position(|n| n == text)
                        .ok_or(Refusal::dotty_error("Select.overloaded with an unknown argument name"))?
                }
                _ if seen_named => {
                    return unsupported("Select.overloaded with a positional argument after a named one");
                }
                _ => i,
            };
            let slot = ordered
                .get_mut(at)
                .ok_or(Refusal::dotty_error("Select.overloaded with more arguments than parameters"))?;
            if slot.replace(t).is_some() {
                return Err(Refusal::dotty_error("Select.overloaded with an argument given twice"));
            }
        }
        Ok(ordered)
    }

    /// Whether method `m` of `qual`, of method type `info`, has a default getter (dotty's
    /// `hasDefaultParams`).
    fn has_defaults(&mut self, qual: TNodeId, m: SymbolId, info: TypeId) -> bool {
        let count: usize = self.u.param_clauses(info).iter().map(|(_, ps)| ps.len()).sum();
        let (tpe, name) = (self.tpd.tpe(qual), self.u.symbol(m).name.clone());
        (1..=count).any(|i| !self.u.member_of_type(tpe, &format!("{name}$default${i}")).is_empty())
    }

    /// The default argument of parameter `i` of method `m` of `qual`, `qual.m$default$N[targs]`.
    fn default_arg(&mut self, qual: TNodeId, m: SymbolId, i: usize, targs: &[TypeId]) -> Fallible<TNodeId> {
        let name = format!("{}$default${}", self.u.symbol(m).name, i + 1);
        let tpe = self.tpd.tpe(qual);
        let getter = self.u.member_of_type(tpe, &name).first().copied();
        let getter = getter.ok_or(Refusal::dotty_error(
            "Select.overloaded without an argument of a parameter without default",
        ))?;
        let sel = self.selected(qual, getter, targs)?;
        let info = self.u.widen(self.tpd.tpe(sel));
        match *self.u.ty(info) {
            Type::Poly { .. } | Type::Method { .. } => {
                unsupported("Select.overloaded of a default getter with parameters")
            }
            _ => Ok(sel),
        }
    }
}
