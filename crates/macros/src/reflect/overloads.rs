// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//   compiler/src/dotty/tools/dotc/ast/tpd.scala
//   compiler/src/dotty/tools/dotc/ast/Trees.scala
//! `Select.overloaded` (dotty's `applyOverloaded`): the only member of the name, else the
//! one the typer chooses for the arguments; `Select.unique`.

use super::{Fallible, unsupported};
use crate::host::Host;
use syntax::ast::Span;
use tasty::tags::PRIVATE;
use tasty::{SymbolId, TypeId};
use typer::inlining::{CallArg, OverloadedCall};
use typer::tpd::{TNodeId, Tree as T};

impl Host {
    /// `Select.unique(qual, name)`; none if `qual` has several members named `name`, for which
    /// dotty's assertion fails; refused for no such member, which dotty reports as an error, and
    /// for members alike only in the type of `qual`, as `def m(x: T)` and `def m(x: Int)` of a
    /// `G[Int]`, or that `selected_member` refuses.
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
                let m = self.selected_member(tpe, m)?;
                self.known(m)?;
                Ok(vec![self.reflect().select(qual, m)?])
            }
            _ => Ok(Vec::new()),
        }
    }

    /// Finds the member a selection of `m`, the only one of its name in `tpe`, gives: `m`, but for a
    /// private one outside its class the inherited one it hides (dotty's `accessibleType`), as the
    /// `a` of `A` for `class B(a: Int) extends A(a + 1)`. Refused for an `A & B` whose other side has
    /// a member of a type `m` does not conform to: dotty's selection has both types.
    fn selected_member(&mut self, tpe: TypeId, m: SymbolId) -> Fallible<SymbolId> {
        let (name, private) = (self.u.symbol(m).name.clone(), self.u.symbol(m).flags.has(PRIVATE));
        let class = self.u.symbol(m).owner.filter(|&o| private && self.u.is_class(o));
        if let Some(class) = class {
            let owner = self.owner;
            let companion = self.companion_module(Some(class)).and_then(|c| self.u.module_class(c));
            let linked = companion.or_else(|| self.u.companion_class(class));
            let within = |c| typer::sealed::is_contained_in(&self.u, owner, c);
            if !within(class) && !linked.is_some_and(within) {
                let inherited = self.denoted_terms(tpe, &name, false)?;
                return Ok(if let [other] = inherited[..] { other } else { m });
            }
        }

        let own = self.member_type(tpe, m)?;
        for other in self.met_terms(tpe, &name)? {
            let met = self.member_type(tpe, other)?;
            if other != m && !self.u.is_subtype(own, met) {
                return unsupported("Select.unique of a member of both sides of an intersection");
            }
        }
        Ok(m)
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
            _ => {
                for &m in &members {
                    self.known(m)?;
                }
                let args = terms.iter().map(|&t| self.call_arg(t)).collect();
                self.answered_choice(OverloadedCall { qual: tpe, members, targs: targs.len(), args, to })?
            }
        };
        self.applied_with_defaults(qual, chosen, &targs, &terms)
    }

    /// Reads the name and the type of argument `t` of an overloaded call.
    fn call_arg(&self, t: TNodeId) -> CallArg {
        match *self.tpd.tree(t) {
            T::NamedArg { name, arg } => {
                CallArg { name: Some(self.names.text(name.name).to_owned()), tpe: self.tpd.tpe(arg) }
            }
            _ => CallArg { name: None, tpe: self.tpd.tpe(t) },
        }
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
