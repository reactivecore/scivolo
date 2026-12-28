// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! The application `Select.overloaded` builds (dotty's `ApplyToTyped`): named arguments put in
//! parameter order, missing ones the default getters' results.

use super::adapted_args::{Clause, Ordered};
use super::named_arguments::{Argument, reordered};
use super::{Fallible, Refusal, unsupported};
use crate::host::Host;
use tasty::{SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree as T};

impl Host {
    /// Builds `qual.m[targs](terms)`: the arguments adapted, a repeated parameter's packed; with a
    /// default or reordered argument in a block of the values its receiver and arguments are
    /// lifted into, in the order given. Refused for a parameter without an argument and without a
    /// default one, for more arguments than parameters, for names `reordered` refuses, for a
    /// member that is no method, and to ask the typer about a function value.
    pub fn applied_with_defaults(
        &mut self,
        qual: TNodeId,
        m: SymbolId,
        targs: &[TypeId],
        terms: &[TNodeId],
    ) -> Fallible<TNodeId> {
        let fun = self.selected(qual, m, targs)?;
        let info = self.u.widen(self.tpd.tpe(fun));
        let Some(clause) = self.first_clause(info) else {
            return Err(Refusal::dotty_error("Select.overloaded of a member that takes no parameters"));
        };
        let ordered = self.ordered(&clause, terms)?;
        let adapted = self.adapted_args(&clause, &ordered)?;
        self.check_annotation_args(&clause, &adapted)?;
        let complex = self.has_defaults(qual, m, info);
        let (mut qual, mut defs) = (qual, Vec::new());
        let lifted_fun = adapted.contains(&None);
        if lifted_fun {
            qual = self.lifted_prefix(qual, &mut defs, complex)?;
        }
        let mut typed = Vec::new();
        for (i, arg) in adapted.into_iter().enumerate() {
            typed.push(arg.map_or_else(|| self.default_arg(qual, m, i, targs), Ok)?);
        }

        let given = ordered.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
        let in_order =
            given == terms.len() && ordered[..given].iter().zip(terms).all(|(o, &t)| *o == Some(t));
        if !in_order && !terms.iter().all(|&t| self.pure(|p| p.is_pure_expr(t))) {
            if !lifted_fun {
                qual = self.lifted_prefix(qual, &mut defs, complex)?;
            }
            let position = |i: usize| ordered.get(i).copied().flatten();
            let position = |i: usize| position(i).and_then(|a| terms.iter().position(|&t| t == a));
            let mut arg_defs = self.lifted_args(&mut typed, &clause, complex)?;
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

    /// Lifts the arguments `typed` of `clause` that need it into definitions, each with the
    /// index of its parameter (dotty's `liftArgs`).
    fn lifted_args(
        &mut self,
        typed: &mut [TNodeId],
        clause: &Clause,
        complex: bool,
    ) -> Fallible<Vec<(usize, TNodeId)>> {
        let mut arg_defs = Vec::new();
        for (i, (arg, name)) in typed.iter_mut().zip(&clause.names).enumerate() {
            if !self.is_lifted_param(clause.formals[i]) {
                continue;
            }
            let prefix = if name.contains('$') { "" } else { name.as_str() };
            let mut own = Vec::new();
            *arg = self.lifted_arg(*arg, prefix, complex, &mut own)?;
            arg_defs.extend(own.into_iter().map(|d| (i, d)));
        }
        Ok(arg_defs)
    }

    /// Orders `terms` by the parameters of `clause`.
    fn ordered(&mut self, clause: &Clause, terms: &[TNodeId]) -> Fallible<Ordered> {
        let name = |t: TNodeId| match *self.tpd.tree(t) {
            T::NamedArg { name, .. } => Some(self.names.text(name.name).to_owned()),
            _ => None,
        };
        let args: Vec<_> = terms.iter().map(|&t| Argument { name: name(t), value: t }).collect();
        let mut ordered = reordered(&clause.names, &args)?;
        if ordered.len() > clause.names.len() && clause.repeated.is_none() {
            return Err(Refusal::dotty_error("Select.overloaded with more arguments than parameters"));
        }
        if ordered.len() < clause.single() {
            ordered.resize(clause.single(), None);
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
