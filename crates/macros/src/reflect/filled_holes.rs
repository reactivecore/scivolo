// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/quoted/PickledQuotes.scala
//! The types of a quote around a filled hole.

use super::{Fallible, unsupported};
use crate::host::Host;
use tasty::{SymbolId, Type, TypeId, Universe};
use typer::tpd::{TNodeId, Tree as T, lub_of};

impl Host {
    /// Gives `placeholder` in the quote tree `t` the type `tpe` of the tree filling it, and
    /// retypes the selections, applications but of constructors, blocks, `if`, `match` and `try`
    /// expressions and inlined trees around it from their children (dotty's `spliceTerms`, whose
    /// `cpy` retypes the trees around a hole), a block's without its definitions; whether `t` holds
    /// the placeholder. Refuses a selection of a member that the pickled type of the hole lacks
    /// (`Unpickler::hole_selection`) if the filling lacks it too.
    pub fn retype_around(&mut self, t: TNodeId, placeholder: TNodeId, tpe: TypeId) -> Fallible<bool> {
        if t == placeholder {
            self.tpd.get_mut(t).tpe = Some(tpe);
            return Ok(true);
        }
        let mut holds = false;
        for c in self.tpd.children(t).to_vec() {
            holds |= self.retype_around(c, placeholder, tpe)?;
        }
        if holds {
            self.find_member(t)?;
            if let Some(retyped) = self.retyped(t) {
                self.tpd.get_mut(t).tpe = Some(retyped);
            }
        }
        Ok(holds)
    }

    /// Gives `t`, if it is a selection of a term without its symbol, the member of its qualifier's
    /// type of its name that takes no parameters, but for the `apply` of a polymorphic function,
    /// which has none.
    fn find_member(&mut self, t: TNodeId) -> Fallible<()> {
        let T::Select { qualifier, name } = *self.tpd.tree(t) else { return Ok(()) };
        if name.is_type || self.tpd.sym(t).is_some() {
            return Ok(());
        }
        let prefix = self.tpd.tpe(qualifier);
        if self.u.poly_function_apply_of(prefix).is_some() {
            return Ok(());
        }
        let prefix = self.u.widen(prefix);
        let name = self.names.text(name.name).to_owned();
        let found = self.u.member_of_type(prefix, &name);
        let found: Vec<_> = found.into_iter().filter(|&m| self.is_unsigned(m)).collect();
        let [m] = found[..] else {
            return unsupported("a quote selecting an unknown or overloaded member of a spliced tree");
        };
        self.tpd.get_mut(t).sym = Some(m);
        Ok(())
    }

    /// Whether `m` is a term without parameter lists, whose selections TASTy does not sign.
    fn is_unsigned(&mut self, m: SymbolId) -> bool {
        let info = self.u.info(m);
        self.u.symbol(m).kind.is_term() && !matches!(self.u.ty(info), Type::Method { .. } | Type::Poly { .. })
    }

    /// The type of node `t` from the types of its children, `None` to keep its own.
    fn retyped(&mut self, t: TNodeId) -> Option<TypeId> {
        match *self.tpd.tree(t) {
            T::Select { qualifier, .. } => {
                let m = self.tpd.sym(t)?;
                let prefix = self.tpd.get(qualifier).tpe?;
                Some(self.u.intern_type(Type::Sym(Some(prefix), m)))
            }
            T::Apply { fun, args } => {
                let meth = self.tpd.sym(self.tpd.meth_part(fun));
                if meth.is_some_and(|m| self.u.is_constructor(m)) {
                    return None;
                }
                let args = self.tpd.items(args).to_vec();
                self.reflect().apply_type(fun, &args).ok()
            }
            T::TypeApply { fun, args } => {
                let args = self.tpd.items(args).to_vec();
                self.reflect().type_apply_type(fun, &args).ok()
            }
            T::Inlined { expansion, .. } => self.tpd.get(expansion).tpe,
            T::If { thenp, elsep, .. } => Some(lub_of(&self.tpd, &mut self.u, &[thenp, elsep])),
            T::Match { cases, .. } => {
                let cases = self.tpd.items(cases).to_vec();
                Some(lub_of(&self.tpd, &mut self.u, &cases))
            }
            T::Try { expr, cases, .. } => {
                let parts = [&[expr], self.tpd.items(cases)].concat();
                Some(lub_of(&self.tpd, &mut self.u, &parts))
            }
            T::Block { stats, expr } => {
                let locals: Vec<_> = self.tpd.items(stats).iter().filter_map(|&s| self.tpd.sym(s)).collect();
                let tpe = self.tpd.get(expr).tpe?;
                let local = |u: &Universe, t: TypeId| {
                    u.any_part(t, &mut |u, part| u.sym_of(part).is_some_and(|s| locals.contains(&s)))
                };
                if !local(&self.u, tpe) {
                    return Some(tpe);
                }
                let widened = self.u.widen(tpe);
                (!local(&self.u, widened)).then_some(widened)
            }
            _ => None,
        }
    }
}
