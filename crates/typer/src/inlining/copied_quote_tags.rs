// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/staging/HealType.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! The tags of a copied quote: those of the original, mapped, and those the call gives.

use super::Inlining;
use crate::tpd::{TNodeId, TaggedType, Tree as T, TreeTypeMap, tagged_type};
use crate::unpickle::{Quotes, called, level_zero_types};
use syntax::ast::Span;
use syntax::diag::{ErrorMessageId, Message};
use tasty::{Type, TypeId, Universe};

impl Inlining<'_> {
    /// Gives `copy`, made from `t` with map `m`, the tags of `t` if it is a quote: for each abstract
    /// type (`tagged_type`) in a type of a tag of `t` mapped by `m`, the stable path a search for its
    /// `Type` finds at the outermost call (dotty's `tryHeal` after the inlining), its tag of `t`
    /// mapped where that search cannot run, else the given of the quote pattern binding it; a type
    /// without a path to its `Type` gets no tag, which `heal_quotes` reports or the lowering refuses.
    pub fn copy_quote_tags(&mut self, m: &TreeTypeMap, t: TNodeId, copy: TNodeId) {
        let tags = self.tpd.quote_tags(t).to_vec();
        if tags.is_empty() {
            return;
        }
        let mut used: Vec<(TaggedType, TypeId)> = Vec::new();
        let mut copied = Vec::new();
        for (tpe, path) in tags {
            let (tpe, path) = (self.map_type(m, tpe), self.map_type(m, path));
            copied.push((tpe, path));
            self.u.any_part_mut(tpe, &mut |u, x| {
                if let Some(tagged) = tagged_type(u, x)
                    && !u.is_static_symbol(tagged.sym)
                    && u.alias_of(tagged.sym).is_none()
                    && !used.iter().any(|(t, _)| t.tpe == tagged.tpe)
                {
                    used.push((tagged, x));
                }
                false
            });
        }
        let mut mapped = Vec::new();
        for (tagged, x) in used {
            let evidence = match self.type_evidence(x) {
                Ok(found) => found,
                Err(()) => copied.iter().find(|&&(t, _)| t == tagged.tpe).map(|&(_, path)| path),
            };
            mapped.extend(self.evidence_path(evidence, &tagged).map(|p| (tagged.tpe, p)));
        }
        if !mapped.is_empty() {
            self.tpd.set_quote_tags(copy, mapped);
        }
    }

    /// Gives each quote at level 0 of `expansion`, the expansion of an outermost inline call after
    /// the typer, a tag for each abstract type of level 0 its body refers to without one
    /// (`level_zero_types`): the reference to a term an implicit search of its `Type` at the call
    /// finds, else the given of the quote pattern binding it; reports dotty's `QuotedTypeMissing`
    /// (E202) where there is neither (dotty's `HealType.tryHeal` in `Staging`, after the
    /// inlining). Leaves the tags as they are in a transparent expansion of the typer, without the
    /// call's context and where the search is refused, which the lowering then refuses.
    pub fn heal_quotes(&mut self, expansion: TNodeId) {
        if self.transparent_only || self.ctx.is_none() {
            return;
        }
        let Some(quotes) = Quotes::of(self.u) else { return };
        let mut todo = vec![(expansion, 0)];
        while let Some((t, level)) = todo.pop() {
            if level == 0 {
                self.heal_quote(t, &quotes);
            }
            let inner = level + self.staging_level(t);
            todo.extend(self.tpd.children(t).into_iter().rev().map(|c| (c, inner)));
        }
    }

    /// Heals `t` as `heal_quotes` does if it is a quote `'{ e }(quotes)` or `Type.of[T](quotes)`.
    fn heal_quote(&mut self, t: TNodeId, quotes: &Quotes) {
        let Some((key, body)) = self.quote_parts(t, quotes) else { return };
        let mut tags = self.tpd.quote_tags(key).to_vec();
        let mut missing = level_zero_types(self.u, self.tpd, quotes.splice, vec![body]);
        missing.retain(|m| !tags.iter().any(|&(t, _)| t == m.tpe));
        for tagged in missing {
            let Ok(found) = self.type_evidence(tagged.tpe) else { break };
            match self.evidence_path(found, &tagged) {
                Some(path) => tags.push((tagged.tpe, path)),
                None => self.quoted_type_missing(body, tagged.tpe),
            }
        }
        if !tags.is_empty() {
            self.tpd.set_quote_tags(key, tags);
        }
    }

    /// The tree the tags of quote `t` are recorded on and its body: the application itself for
    /// `'{ e }(quotes)`, `Type.of[T]` for `Type.of[T](quotes)`.
    fn quote_parts(&self, t: TNodeId, quotes: &Quotes) -> Option<(TNodeId, TNodeId)> {
        let T::Apply { fun, .. } = *self.tpd.tree(t) else { return None };
        let (key, call) = match *self.tpd.tree(fun) {
            T::Select { qualifier, .. } => (t, qualifier),
            T::TypeApply { .. } => (fun, t),
            _ => return None,
        };
        let m = called(self.tpd, call)?;
        let T::Apply { fun, args } = *self.tpd.tree(call) else { return None };
        let T::TypeApply { args: targs, .. } = *self.tpd.tree(fun) else { return None };
        let body = match m {
            _ if m == quotes.quote && key == t => *self.tpd.items(args).first()?,
            _ if m == quotes.type_of && key == fun => *self.tpd.items(targs).first()?,
            _ => return None,
        };
        Some((key, body))
    }

    /// The `Type[tpe]` a search at the outermost call finds, none if it finds none; `Err` where the
    /// search is refused or has no context of the call.
    fn type_evidence(&mut self, tpe: TypeId) -> Result<Option<TypeId>, ()> {
        let pt = self.quoted_type_of(tpe);
        let found = self.summon(pt, self.outermost_span).map_err(|_| ())?;
        Ok(found.map(|f| self.tpd.tpe(f)))
    }

    /// `evidence` if it is a reference to a term, else the given of the quote pattern binding
    /// `tagged`, if any.
    fn evidence_path(&mut self, evidence: Option<TypeId>, tagged: &TaggedType) -> Option<TypeId> {
        match evidence.filter(|&p| self.u.sym_of(p).is_some_and(|s| self.u.symbol(s).kind.is_term())) {
            Some(p) => Some(p),
            None => self.tpd.pattern_given(tagged.sym).map(|g| self.u.intern_type(Type::Sym(None, g))),
        }
    }

    /// `scala.quoted.Type[tpe]`.
    fn quoted_type_of(&mut self, tpe: TypeId) -> TypeId {
        let tycon = self.u.class_ref(tasty::defn::QUOTED_TYPE);
        self.u.intern_applied(tycon, &[tpe])
    }

    /// The span of the first type tree in `body` whose type refers to tag key `tagged`.
    fn first_reference(&mut self, body: TNodeId, tagged: TypeId) -> Option<Span> {
        let trees = self.tpd.subtrees(body).into_iter().filter(|&t| self.tpd.is_type_tree(t));
        let typed: Vec<(TNodeId, TypeId)> = trees.filter_map(|t| Some((t, self.tpd.get(t).tpe?))).collect();
        let refers = |u: &mut Universe, tpe| {
            u.any_part_mut(tpe, &mut |u, x| tagged_type(u, x).is_some_and(|k| k.tpe == tagged))
        };
        typed.into_iter().find(|&(_, tpe)| refers(self.u, tpe)).map(|(t, _)| self.tpd.span(t))
    }

    /// Reports dotty's `QuotedTypeMissing` of tag key `tpe` in quote body `body`: at the first type
    /// tree referring to it if that tree is inside the outermost call (a type argument of the
    /// call), else at the call.
    fn quoted_type_missing(&mut self, body: TNodeId, tpe: TypeId) {
        let inner = self.first_reference(body, tpe).unwrap_or(self.tpd.span(body));
        let call = self.outermost_span;
        let at = if inner.exists() && call.contains(inner) { inner } else { call };
        let witness = self.quoted_type_of(tpe);
        let (tpe, witness) = (self.u.show_user(tpe), self.u.show_user(witness));
        let text = format!("Reference to {tpe} within quotes requires a given {witness} in scope");
        self.count_speculative_error();
        let msg = Message::of_kind(ErrorMessageId::QuotedTypeMissing, "Staging Issue", text);
        self.host.inlined_error(at, inner, msg);
    }
}
