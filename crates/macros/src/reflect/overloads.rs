// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! `Select.overloaded` (dotty's `applyOverloaded`): the only member of the name, else the
//! alternative applicable to the arguments and more specific than the other applicable ones,
//! without implicit conversions.

use super::{Fallible, unsupported};
use crate::host::Host;
use syntax::ast::Span;
use tasty::{SymbolId, Type, TypeId};
use typer::tpd::{TNodeId, Tree as T};

impl Host {
    /// `Select.overloaded(qual, name, targs, args)`, `rest` the `n` type arguments and the
    /// arguments.
    pub fn select_overloaded(
        &mut self,
        qual: TNodeId,
        n: i32,
        rest: Vec<i32>,
        name: String,
    ) -> Fallible<TNodeId> {
        self.select_overloaded_to(qual, n, None, rest, name)
    }

    /// `Select.overloaded(qual, name, targs, args, returnType)`, `rest` as for
    /// `select_overloaded`.
    pub fn select_overloaded_returning(
        &mut self,
        qual: TNodeId,
        n: i32,
        to: TypeId,
        rest: Vec<i32>,
        name: String,
    ) -> Fallible<TNodeId> {
        self.select_overloaded_to(qual, n, Some(to), rest, name)
    }

    fn select_overloaded_to(
        &mut self,
        qual: TNodeId,
        n: i32,
        to: Option<TypeId>,
        rest: Vec<i32>,
        name: String,
    ) -> Fallible<TNodeId> {
        let (targs, terms) = rest.split_at((n as usize).min(rest.len()));
        let targs = targs.iter().map(|&t| self.type_of(t as u32)).collect::<Result<Vec<_>, _>>()?;
        let terms = terms.iter().map(|&t| self.seen_tree(t as u32)).collect::<Result<Vec<_>, _>>()?;
        let tpe = self.tpd.tpe(qual);
        let members = self.denoted_terms(tpe, &name)?;
        let chosen = match members[..] {
            [m] => m,
            _ => self.most_specific(qual, &members, (&targs, &terms), to)?,
        };
        self.applied_with_defaults(qual, chosen, &targs, &terms)
    }

    /// The term members named `name` of `tpe`, inherited overloads included, as `andThen(Lens)`
    /// beside `andThen(Iso)` of a subclass (dotty's `Type.member`).
    fn denoted_terms(&mut self, tpe: TypeId, name: &str) -> Fallible<Vec<SymbolId>> {
        let widened = self.u.widen(tpe);
        if let Some(c) = self.u.class_symbol(widened).filter(|&c| self.u.is_class(c)) {
            return self.members_by_name(c, name, false);
        }
        let mut members = self.u.member_of_type(tpe, name);
        members.retain(|&m| self.u.symbol(m).kind.is_term());
        Ok(members)
    }

    /// The alternative of `members` with as many type parameters as `targs`, applicable to
    /// `terms`, its result conforming to `to`, and more specific than the others.
    fn most_specific(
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
            if let Some(params) = self.params(fun)
                && params.len() == arg_types.len()
                && arg_types.iter().zip(&params).all(|(&a, &p)| self.u.is_subtype(a, p))
            {
                let fits = match to {
                    Some(to) => self.result_conforms(fun, to)?,
                    None => true,
                };
                if fits {
                    applicable.push((m, params));
                }
            }
        }
        let best = (0..applicable.len()).find(|&i| {
            (0..applicable.len()).all(|j| i == j || self.is_better(&applicable[i], &applicable[j]))
        });
        match best {
            Some(i) => Ok(applicable[i].0),
            None => unsupported("Select.overloaded without one most specific applicable alternative"),
        }
    }

    /// Determines whether alternative `a` of its parameter types is better than `b`: by a point
    /// for more specific parameter types and one for a class that derives from the other's (dotty's
    /// `compareWithTypes`).
    fn is_better(&mut self, a: &(SymbolId, Vec<TypeId>), b: &(SymbolId, Vec<TypeId>)) -> bool {
        let mut as_good =
            |x: &[TypeId], y: &[TypeId]| x.iter().zip(y).all(|(&p, &q)| self.u.is_subtype(p, q));
        let (wins, loses) = (as_good(&a.1, &b.1), as_good(&b.1, &a.1));

        let owners = (self.u.symbol(a.0).owner, self.u.symbol(b.0).owner);
        let (Some(x), Some(y)) = owners else { return wins && !loses };
        if x != y && self.u.derives_from(x, y) {
            return wins || !loses;
        }
        wins && !loses
    }

    /// `qual.m[targs]`, at the start of the expansion.
    pub fn selected(&mut self, qual: TNodeId, m: SymbolId, targs: &[TypeId]) -> Fallible<TNodeId> {
        let sel = self.reflect().select(qual, m)?;
        let fun = match targs.is_empty() {
            true => sel,
            false => self.reflect().applied_to_types(sel, targs)?,
        };
        let at = Span::at(self.expansion.start());
        for t in [sel, fun] {
            self.tpd.get_mut(t).span = at;
        }
        Ok(fun)
    }

    /// The parameter types of the method type of `fun`, by-name ones as their results, if it has
    /// an explicit clause and no implicit one after it.
    fn params(&mut self, fun: TNodeId) -> Option<Vec<TypeId>> {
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
        Some(types.params_of(params).iter().map(|&(_, p)| by_value(p)).collect())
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
