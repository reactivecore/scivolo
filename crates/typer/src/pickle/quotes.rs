// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreePickler.scala
//! Quotes, splices and quote patterns (the `Quote`, `Splice`, `QuotePattern` and
//! `SplicePattern` cases of dotty's `pickleTree`).

use super::{Refusal, TreePickler};
use crate::tpd::{List, TNodeId, Tree as T};
use tasty::TypeId;
use tasty::defn::{RUNTIME_QUOTE, RUNTIME_SPLICE};
use tasty::tags::{EXPLICITtpt, QUOTE, QUOTEPATTERN, SPLICE, SPLICEPATTERN};

/// A quote `'{ body }` or a splice `${ body }`, typed as a call of
/// `scala.quoted.runtime.Expr.quote[T](body)` or `splice[T](body)`.
pub struct Staged {
    tag: u8,
    pub body: TNodeId,
    /// `T`: the type of a quote's body, of a splice.
    tpe: TypeId,
}

impl TreePickler<'_> {
    /// Determines whether `id` is a quote or a splice.
    pub fn staged(&self, id: TNodeId) -> Option<Staged> {
        let T::Apply { fun, args } = *self.tpd.tree(id) else { return None };
        let T::TypeApply { fun: method, args: targs } = *self.tpd.tree(fun) else { return None };
        let (&[body], &[targ]) = (self.tpd.items(args), self.tpd.items(targs)) else { return None };
        let sym = self.tpd.sym(method)?;
        let (tag, full_name) = match self.u.symbol(sym).name.as_str() {
            "quote" => (QUOTE, RUNTIME_QUOTE),
            "splice" => (SPLICE, RUNTIME_SPLICE),
            _ => return None,
        };
        if !self.u.has_full_name(sym, full_name) {
            return None;
        }
        Some(Staged { tag, body, tpe: self.tpd.tpe(targ) })
    }

    /// Pickles quote or splice `staged`.
    pub fn staged_tree(&mut self, staged: Staged) -> Result<(), Refusal> {
        self.with_length(staged.tag, &mut |p| {
            p.tree(staged.body)?;
            p.ty(staged.tpe, false)
        })
    }

    /// Pickles quote pattern `id`, `'{ body }` or `'[ body ]` with `quotes` and type bindings
    /// `bindings`.
    pub fn quote_pattern(
        &mut self,
        id: TNodeId,
        bindings: List,
        body: TNodeId,
        quotes: TNodeId,
    ) -> Result<(), Refusal> {
        let tpe = self.tpd.get(id).tpe.ok_or("a quote pattern without a type")?;
        let bindings = self.tpd.items(bindings).to_vec();
        self.with_length(QUOTEPATTERN, &mut |p| {
            if p.tpd.is_type_tree(body) {
                p.byte(EXPLICITtpt);
            }
            p.tree(body)?;
            p.tree(quotes)?;
            p.ty(tpe, false)?;
            bindings.iter().try_for_each(|&b| p.tree(b))
        })
    }

    /// Pickles splice pattern `id`, `$body` or `$body[typeargs](args)`.
    pub fn splice_pattern(
        &mut self,
        id: TNodeId,
        body: TNodeId,
        typeargs: List,
        args: List,
    ) -> Result<(), Refusal> {
        let tpe = self.tpd.get(id).tpe.ok_or("a splice pattern without a type")?;
        let (typeargs, args) = (self.tpd.items(typeargs).to_vec(), self.tpd.items(args).to_vec());
        self.with_length(SPLICEPATTERN, &mut |p| {
            p.tree(body)?;
            p.ty(tpe, false)?;
            for &t in &typeargs {
                p.byte(EXPLICITtpt);
                p.tree(t)?;
            }
            args.iter().try_for_each(|&a| p.tree(a))
        })
    }
}
