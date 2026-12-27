// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! `Select.overloaded` (dotty's `applyOverloaded`): the only member of the name, else the
//! alternative applicable to the arguments and more specific than the other applicable ones,
//! without implicit conversions.

use super::Fallible;
use crate::host::Host;
use syntax::ast::Span;
use tasty::{SymbolId, TypeId};
use typer::tpd::TNodeId;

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
    pub fn denoted_terms(&mut self, tpe: TypeId, name: &str) -> Fallible<Vec<SymbolId>> {
        let widened = self.u.widen(tpe);
        if let Some(c) = self.u.class_symbol(widened).filter(|&c| self.u.is_class(c)) {
            return self.members_by_name(c, name, false);
        }
        let mut members = self.u.member_of_type(tpe, name);
        members.retain(|&m| self.u.symbol(m).kind.is_term());
        Ok(members)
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
}
