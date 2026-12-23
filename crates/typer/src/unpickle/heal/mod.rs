// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/staging/HealType.scala
//   compiler/src/dotty/tools/dotc/staging/CrossStageSafety.scala
//! The tags of the quotes of a file read from TASTy, which dotty's `Staging` finds after the
//! pickler and our typer while typing a source (`record_quote_tags`).

mod evidence;
mod quotes;

use crate::tpd::{TNodeId, TaggedType, Tpd, Tree as T, tagged_type};
use quotes::Quotes;
use rustc_hash::FxHashSet;
use tasty::{Kind, SymbolId, TypeId, Universe};

/// Records the tags of the quotes at level 0 of unit `root` read from TASTy (`Tpd::quote_tags`):
/// for each abstract type `T` or `p.T` (`tagged_type`) of level 0 a quote's body refers to
/// outside its splices, aliases dealiased, the `Type` parameter of an enclosing method, the
/// implicit or given value of an enclosing block before the quote, the implicit or given member
/// of an enclosing class or the given of an enclosing quote pattern standing for it, its type
/// dealiased.
/// A type without one gets no tag, which the lowering refuses.
pub fn quote_tags(u: &mut Universe, tpd: &mut Tpd, root: TNodeId) {
    let Some(quotes) = Quotes::of(u) else { return };
    let mut healer = Healer { u, tpd, quotes, evidence: Vec::new(), level: 0 };
    healer.walk(root);
}

/// Records the tags of the quotes at level 0 of definition `def` of member `meth` read from TASTy
/// alone, as `quote_tags` does in its unit: with the implicit and given members of the classes
/// enclosing `meth`.
pub fn member_quote_tags(u: &mut Universe, tpd: &mut Tpd, def: TNodeId, meth: SymbolId) {
    let Some(quotes) = Quotes::of(u) else { return };
    let mut classes: Vec<SymbolId> = std::iter::successors(u.symbol(meth).owner, |&o| u.symbol(o).owner)
        .filter(|&o| u.is_class(o))
        .collect();
    classes.reverse();
    let mut healer = Healer { u, tpd, quotes, evidence: Vec::new(), level: 0 };
    for c in classes {
        healer.member_evidence(c);
    }
    healer.walk(def);
}

struct Healer<'a> {
    u: &'a mut Universe,
    tpd: &'a mut Tpd,
    quotes: Quotes,
    /// The `Type` of each type (`TaggedType::tpe`) in scope that has one, innermost last.
    evidence: Vec<(TypeId, TypeId)>,
    /// The quote level: quotes add one, splices take one.
    level: i32,
}

impl Healer<'_> {
    fn walk(&mut self, t: TNodeId) {
        let scope = self.evidence.len();
        let outer = self.level;
        match *self.tpd.tree(t) {
            T::DefDef { .. } => {
                for c in self.tpd.children(t) {
                    self.parameter_evidence(c);
                }
            }
            T::CaseDef { pat, .. } => self.pattern_evidence(pat),
            T::TypeDef { .. } => {
                if let Some(c) = self.tpd.sym(t).filter(|&c| self.u.is_class(c)) {
                    self.member_evidence(c);
                }
            }
            _ => {}
        }
        if self.level == 0 {
            self.tag_applied(t);
        }
        match self.called(t) {
            Some(s) if s == self.quotes.quote || s == self.quotes.type_of => {
                if self.level == 0 {
                    self.tag(t, s == self.quotes.type_of);
                }
                self.level += 1;
            }
            Some(s) if s == self.quotes.splice => self.level -= 1,
            _ => {}
        }
        if let T::QuotePattern { body, bindings, .. } = *self.tpd.tree(t)
            && self.level == 0
        {
            let roots = [&[body][..], self.tpd.items(bindings)].concat();
            self.record_all(t, roots);
        }
        let block = matches!(self.tpd.tree(t), T::Block { .. });
        for c in self.tpd.children(t) {
            self.walk(c);
            if block {
                self.local_evidence(c);
            }
        }
        self.level = outer;
        self.evidence.truncate(scope);
    }

    /// The method `t` calls with one type argument, `m[T](arg)` or `m[T]`.
    fn called(&self, t: TNodeId) -> Option<SymbolId> {
        let fun = match *self.tpd.tree(t) {
            T::Apply { fun, .. } => fun,
            _ => return None,
        };
        let T::TypeApply { fun, .. } = *self.tpd.tree(fun) else { return None };
        self.tpd.sym(fun)
    }

    /// Records the tags of quote `t` applied to its `Quotes` (`'{ e }.apply(quotes)`) on that
    /// application, as the lowering pickles it.
    fn tag_applied(&mut self, t: TNodeId) {
        let T::Apply { fun, .. } = *self.tpd.tree(t) else { return };
        let T::Select { qualifier, .. } = *self.tpd.tree(fun) else { return };
        if self.called(qualifier) != Some(self.quotes.quote) {
            return;
        }
        let T::Apply { args, .. } = *self.tpd.tree(qualifier) else { return };
        if let Some(&body) = self.tpd.items(args).first() {
            self.record(t, body);
        }
    }

    /// Records the tags of quote `t`: of `Type.of[T](quotes)` on its type application.
    fn tag(&mut self, t: TNodeId, is_type: bool) {
        let T::Apply { fun, args } = *self.tpd.tree(t) else { return };
        let T::TypeApply { args: targs, .. } = *self.tpd.tree(fun) else { return };
        let (quote, body) = match is_type {
            true => (fun, self.tpd.items(targs).first().copied()),
            false => (t, self.tpd.items(args).first().copied()),
        };
        if let Some(body) = body {
            self.record(quote, body);
        }
    }

    /// Records the tags of `quote` of body `body`.
    fn record(&mut self, quote: TNodeId, body: TNodeId) {
        self.record_all(quote, vec![body]);
    }

    /// Records the tags of `quote` of the trees `todo`: the types of their trees, aliases
    /// dealiased, and the bounds of the type variables they bind.
    fn record_all(&mut self, quote: TNodeId, mut todo: Vec<TNodeId>) {
        let (mut defined, mut used, mut seen) = (FxHashSet::default(), Vec::new(), FxHashSet::default());
        while let Some(t) = todo.pop() {
            let node = self.tpd.get(t);
            let mut types: Vec<TypeId> = node.tpe.into_iter().collect();
            if matches!(node.tree, T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. } | T::Bind { .. }) {
                defined.extend(node.sym);
                let bound = node.sym.filter(|&s| self.u.symbol(s).kind == Kind::Type);
                types.extend(bound.map(|s| self.u.info(s)));
            }
            while let Some(tpe) = types.pop() {
                let mut aliased = Vec::new();
                self.u.any_part_mut(tpe, &mut |u, x| {
                    if let Some(tagged) = tagged_type(u, x)
                        && !used.iter().any(|t: &TaggedType| t.tpe == tagged.tpe)
                    {
                        used.push(tagged);
                    }
                    aliased.extend(u.referenced_alias(x));
                    false
                });
                types.extend(aliased.into_iter().filter(|&a| seen.insert(a)));
            }
            if self.called(t) != Some(self.quotes.splice) {
                todo.extend(self.tpd.children(t).iter().rev());
            }
        }
        let used: Vec<TypeId> = used
            .into_iter()
            .filter(|t| self.is_level_zero_type(t.sym) && !self.defined_within(t.root, &defined))
            .map(|t| t.tpe)
            .collect();
        let found = |tpe| self.evidence.iter().rev().find(|&&(t, _)| t == tpe).copied();
        let tags: Vec<(TypeId, TypeId)> = used.into_iter().filter_map(found).collect();
        if !tags.is_empty() {
            self.tpd.set_quote_tags(quote, tags);
        }
    }

    /// Whether `s` or an owner of it is among `defined`.
    fn defined_within(&self, s: SymbolId, defined: &FxHashSet<SymbolId>) -> bool {
        std::iter::successors(Some(s), |&o| self.u.symbol(o).owner).any(|o| defined.contains(&o))
    }

    fn is_level_zero_type(&mut self, s: SymbolId) -> bool {
        matches!(self.u.symbol(s).kind, Kind::Type | Kind::TypeParam)
            && !self.u.is_static_symbol(s)
            && self.u.alias_of(s).is_none()
    }
}
