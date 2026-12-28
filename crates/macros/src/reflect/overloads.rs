// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/typer/Applications.scala
//! `Select.overloaded` (dotty's `applyOverloaded`): the only member of the name, else the
//! alternative applicable to the arguments and more specific than the other applicable ones,
//! without implicit conversions; `Select.unique`.

use super::{Fallible, unsupported};
use crate::host::Host;
use syntax::ast::Span;
use tasty::{SymbolId, TypeId};
use typer::tpd::TNodeId;

impl Host {
    /// `Select.unique(qual, name)`; none if `qual` has several members named `name`, for which
    /// dotty's assertion fails; refused for no such member, which dotty reports as an error, and
    /// for members alike only in the type of `qual`, as `def m(x: T)` and `def m(x: Int)` of a
    /// `G[Int]`.
    pub fn select_unique(&mut self, qual: TNodeId, name: String) -> Fallible<Vec<TNodeId>> {
        let tpe = self.tpd.tpe(qual);
        self.known_parts(tpe)?;
        let terms = match self.package_of_type(tpe) {
            Some(p) => self.package_members(p, &name, false)?,
            None => self.denoted_terms(tpe, &name, true)?,
        };
        for (i, &m) in terms.iter().enumerate() {
            if terms[..i].iter().any(|&n| self.same_member(tpe, n, m)) {
                return unsupported("Select.unique of overloads alike in the qualifier's type");
            }
        }
        match terms[..] {
            [] => unsupported("Select.unique of a member its qualifier lacks"),
            [m] => {
                self.known(m)?;
                Ok(vec![self.reflect().select(qual, m)?])
            }
            _ => Ok(Vec::new()),
        }
    }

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
        let members = self.denoted_terms(tpe, &name, true)?;
        let chosen = match members[..] {
            [m] => m,
            _ => self.most_specific(qual, &members, (&targs, &terms), to)?,
        };
        self.applied_with_defaults(qual, chosen, &targs, &terms)
    }

    /// `qual.m[targs]`, at the start of the expansion.
    pub fn selected(&mut self, qual: TNodeId, m: SymbolId, targs: &[TypeId]) -> Fallible<TNodeId> {
        self.known(m)?;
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
