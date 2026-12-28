// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/staging/HealType.scala
//   compiler/src/dotty/tools/dotc/ast/TreeMapWithImplicits.scala
//   compiler/src/dotty/tools/dotc/reporting/messages.scala
//! The tags of the quotes of a completed inline expansion, healed at the call.

use super::Inlining;
use crate::defn::ref_type;
use crate::tpd::{TNodeId, TaggedType, Tree as T, tagged_type};
use crate::unpickle::{Quotes, called, class_evidence, evidence_type, import_evidence, level_zero_types};
use syntax::ast::Span;
use syntax::diag::{ErrorMessageId, Message};
use tasty::tags::{GIVEN, IMPLICIT};
use tasty::{Type, TypeId, Universe};

/// The `Type` values of the expansion in scope of a tree, as (`TaggedType::tpe`, path), innermost
/// last.
type Evidence = Vec<(TypeId, TypeId)>;

/// The parts of a quote or quote pattern its tags are found from.
struct QuoteParts {
    /// The tree the tags are recorded on.
    key: TNodeId,
    body: TNodeId,
    /// The definitions of a pattern's type variables.
    bindings: Vec<TNodeId>,
}

impl Inlining<'_> {
    /// Heals the quotes at level 0 of `expansion`, the expansion of an outermost inline call after
    /// the typer, as dotty's `Staging` does after the inlining (`HealType.tryHeal`): each abstract
    /// type of level 0 a quote's body refers to (`level_zero_types`) gets as its tag the innermost
    /// implicit or given `Type` of it the expansion has in scope of the quote (parameters of a
    /// method, values and imports of a block, members of a class, the given of a quote pattern),
    /// else the reference to a term an implicit search of its `Type` at the call finds; reports
    /// dotty's `QuotedTypeMissing` (E202) where that search finds none or another tree. The
    /// bindings of the call's parameters (an explicitly passed `Type`) are not in scope. Leaves
    /// the tags as they are in a transparent expansion of the typer and without the call's
    /// context, and leaves a type without a tag where the search is refused, which the lowering
    /// then refuses.
    pub fn heal_quotes(&mut self, expansion: TNodeId) {
        if self.transparent_only || self.ctx.is_none() {
            return;
        }
        let Some(quotes) = Quotes::of(self.u) else { return };
        self.heal_in(expansion, 0, &mut Vec::new(), &quotes);
    }

    /// Heals the quotes in `t` at quote level `level` with `evidence` in scope of `t`.
    fn heal_in(&mut self, t: TNodeId, level: i32, evidence: &mut Evidence, quotes: &Quotes) {
        let scope = evidence.len();
        match self.tpd.tree(t) {
            T::DefDef { .. } | T::Block { .. } => {
                for c in self.tpd.children(t) {
                    self.given_evidence(c, evidence, quotes);
                    evidence.extend(import_evidence(self.u, self.tpd, self.names, quotes.type_class, c));
                }
            }
            T::TypeDef { .. } => {
                if let Some(c) = self.tpd.sym(t).filter(|&c| self.u.is_class(c)) {
                    evidence.extend(class_evidence(self.u, quotes.type_class, c));
                }
            }
            _ => {}
        }
        if level == 0 {
            self.heal_quote(t, evidence, quotes);
        }
        let inner = level + self.staging_level(t);
        for c in self.tpd.traversed(t) {
            self.heal_in(c, inner, evidence, quotes);
        }
        evidence.truncate(scope);
    }

    /// Adds `def`, if it is an implicit or given value `Type[T]` of an abstract type `T`, to
    /// `evidence`.
    fn given_evidence(&mut self, def: TNodeId, evidence: &mut Evidence, quotes: &Quotes) {
        let (T::ValDef { .. }, Some(s)) = (self.tpd.tree(def), self.tpd.sym(def)) else { return };
        let flags = self.u.symbol(s).flags;
        if !flags.has(IMPLICIT) && !flags.has(GIVEN) {
            return;
        }
        let info = self.u.info(s);
        if let Some(tpe) = evidence_type(self.u, quotes.type_class, info) {
            let path = ref_type(self.u, None, s);
            evidence.push((tpe, path));
        }
    }

    /// Heals `t` as `heal_quotes` does if it is a quote `'{ e }(quotes)` or `Type.of[T](quotes)`,
    /// or a quote pattern.
    fn heal_quote(&mut self, t: TNodeId, evidence: &Evidence, quotes: &Quotes) {
        let Some(QuoteParts { key, body, bindings }) = self.quote_parts(t, quotes) else { return };
        let roots = [&[body][..], &bindings].concat();
        let used = level_zero_types(self.u, self.tpd, quotes.splice, roots);
        let mut tags = self.tpd.quote_tags(key).to_vec();
        tags.retain(|&(t, _)| !used.iter().any(|u| u.tpe == t));
        for tagged in used {
            let path = match self.local_evidence(&tagged, evidence) {
                Some(path) => Some(path),
                None => match self.type_evidence(tagged.tpe) {
                    Ok(found) => {
                        found.filter(|&p| self.u.sym_of(p).is_some_and(|s| self.u.symbol(s).kind.is_term()))
                    }
                    Err(()) => continue,
                },
            };
            match path {
                Some(path) => tags.push((tagged.tpe, path)),
                None => self.quoted_type_missing(body, tagged.tpe),
            }
        }
        self.tpd.set_quote_tags(key, tags);
    }

    /// The innermost of `evidence` for `tagged`, else the given of the quote pattern binding it.
    fn local_evidence(&mut self, tagged: &TaggedType, evidence: &Evidence) -> Option<TypeId> {
        match evidence.iter().rev().find(|&&(t, _)| t == tagged.tpe) {
            Some(&(_, path)) => Some(path),
            None => self.tpd.pattern_given(tagged.sym).map(|g| self.u.intern_type(Type::Sym(None, g))),
        }
    }

    /// The `Type[tpe]` a search at the outermost call finds, none if it finds none; `Err` where the
    /// search is refused.
    fn type_evidence(&mut self, tpe: TypeId) -> Result<Option<TypeId>, ()> {
        let pt = self.quoted_type_of(tpe);
        let found = self.summon(pt, self.outermost_span).map_err(|_| ())?;
        Ok(found.map(|f| self.tpd.tpe(f)))
    }

    /// Builds `scala.quoted.Type[tpe]`.
    fn quoted_type_of(&mut self, tpe: TypeId) -> TypeId {
        let tycon = self.u.class_ref(tasty::defn::QUOTED_TYPE);
        self.u.intern_applied(tycon, &[tpe])
    }

    /// Determines the tree the tags of quote or quote pattern `t` are recorded on, its body and
    /// the bindings of its type variables: the tree is `t` itself for `'{ e }(quotes)` and a
    /// pattern, `Type.of[T]` for `Type.of[T](quotes)`.
    fn quote_parts(&self, t: TNodeId, quotes: &Quotes) -> Option<QuoteParts> {
        if let T::QuotePattern { bindings, body, .. } = *self.tpd.tree(t) {
            return Some(QuoteParts { key: t, body, bindings: self.tpd.items(bindings).to_vec() });
        }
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
        Some(QuoteParts { key, body, bindings: Vec::new() })
    }

    /// The spans of the type trees in `body` whose type refers to tag key `tagged`, in tree order.
    fn references(&mut self, body: TNodeId, tagged: TypeId) -> Vec<Span> {
        let trees = self.tpd.subtrees(body).into_iter().filter(|&t| self.tpd.is_type_tree(t));
        let typed: Vec<(TNodeId, TypeId)> = trees.filter_map(|t| Some((t, self.tpd.get(t).tpe?))).collect();
        let refers = |u: &mut Universe, tpe| {
            u.any_part_mut(tpe, &mut |u, x| tagged_type(u, x).is_some_and(|k| k.tpe == tagged))
        };
        typed.into_iter().filter(|&(_, tpe)| refers(self.u, tpe)).map(|(t, _)| self.tpd.span(t)).collect()
    }

    /// Reports dotty's `QuotedTypeMissing` of tag key `tpe` in quote body `body`: at the first type
    /// tree referring to it inside the outermost call (in a type argument of the call), else at
    /// the call.
    fn quoted_type_missing(&mut self, body: TNodeId, tpe: TypeId) {
        let references = self.references(body, tpe);
        let call = self.outermost_span;
        let in_call = references.iter().copied().find(|&s| s.exists() && call.contains(s));
        let inner = in_call.or(references.first().copied()).unwrap_or(self.tpd.span(body));
        let at = in_call.unwrap_or(call);
        let witness = self.quoted_type_of(tpe);
        let (tpe, witness) = (self.u.show_user(tpe), self.u.show_user(witness));
        let text = format!("Reference to {tpe} within quotes requires a given {witness} in scope");
        self.count_speculative_error();
        let msg = Message::of_kind(ErrorMessageId::QuotedTypeMissing, "Staging Issue", text);
        self.host.inlined_error(at, inner, msg);
    }
}
