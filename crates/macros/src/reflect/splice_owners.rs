// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/quoted/PickledQuotes.scala
//   compiler/src/scala/quoted/runtime/impl/QuotesImpl.scala
//! `Symbol.spliceOwner`.

use super::Fallible;
use super::decode::{NO_ARGUMENTS, symbol};
use crate::host::Host;
use tasty::{Flags, Kind, SymbolId};
use typer::tpd::{TNodeId, Tree as T};

impl Host {
    /// Determines `Symbol.spliceOwner` of the `Quotes` that are the `asQuotes` of symbol `owner`
    /// (`-1` for none) and fill the holes `holes`, pairs of a quote and its hole, outermost first:
    /// the innermost definition around the innermost hole in its quote, else around the next hole
    /// out, else `owner`, else the annotated definition while annotating, else the macro's owner
    /// (dotty's `ctx.owner` of `Quotes` filling a hole in `spliceTerms`, which its `TreeMap` sets
    /// to each definition it enters). In a class, a hole in the parents' arguments is owned by
    /// its primary constructor, one in a statement of its body by its local dummy.
    pub fn splice_owner(&mut self, owner: i32, holes: Vec<i32>) -> Fallible<SymbolId> {
        let holes = holes.chunks(2).map(|pair| match pair {
            &[quote, hole] => self.hole_at(quote, hole),
            _ => Err(NO_ARGUMENTS),
        });
        let holes = holes.collect::<Fallible<Vec<_>>>()?;
        self.owner_in_holes(owner, &holes)
    }

    /// `splice_owner` of the holes `holes`, each after the root of its quote.
    pub fn owner_in_holes(&mut self, owner: i32, holes: &[(TNodeId, TNodeId)]) -> Fallible<SymbolId> {
        for &(root, placeholder) in holes.iter().rev() {
            if let Some(Some(s)) = self.definition_around(root, placeholder) {
                return Ok(s);
            }
        }
        if owner >= 0 {
            return symbol(owner);
        }
        Ok(if self.annotating { self.owner } else { self.macro_owner() })
    }

    /// The innermost owner under `t` of `placeholder`: `None` if `t` does not hold it,
    /// `Some(None)` if no definition is around it.
    pub fn definition_around(&mut self, t: TNodeId, placeholder: TNodeId) -> Option<Option<SymbolId>> {
        if t == placeholder {
            return Some(None);
        }
        let children = self.tpd.children(t).to_vec();
        let inner = children.into_iter().find_map(|c| self.definition_around(c, placeholder))?;
        if inner.is_some() {
            return Some(inner);
        }
        let defines = matches!(self.tpd.tree(t), T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. });
        let Some(s) = self.tpd.sym(t).filter(|_| defines) else { return Some(None) };
        if !self.u.is_class(s) {
            return Some(Some(s));
        }
        Some(Some(self.class_part_owner(t, s, placeholder)))
    }

    /// The owner of `placeholder` in class definition `def` of `class`, outside its members: its
    /// primary constructor in its parents, else its local dummy (dotty's `superCallContext` and
    /// `exprContext`).
    fn class_part_owner(&mut self, def: TNodeId, class: SymbolId, placeholder: TNodeId) -> SymbolId {
        let T::TypeDef { rhs, .. } = *self.tpd.tree(def) else { return class };
        let T::Template { constr, parents, .. } = *self.tpd.tree(rhs) else { return class };
        let parents = self.tpd.items(parents).to_vec();
        if parents.into_iter().any(|p| self.tpd.exists(p, |n| n == placeholder)) {
            return self.tpd.sym(constr).unwrap_or(class);
        }
        match self.tpd.sym(rhs) {
            Some(dummy) if dummy != class => dummy,
            _ => {
                let name = format!("<local {}>", self.u.symbol(class).name);
                let existing =
                    self.u.symbol(class).decls.iter().copied().find(|&d| self.u.symbol(d).name == name);
                existing.unwrap_or_else(|| {
                    super::symbols::local(&mut self.u, &name, Kind::Val, class, Flags::default())
                })
            }
        }
    }
}
