// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/quoted/QuotePatterns.scala
//   compiler/src/scala/quoted/runtime/impl/QuoteMatcher.scala
//! Quote patterns as pickled for `QuoteMatching.ExprMatch` and `TypeMatch` (dotty's
//! `QuotePatterns`): a quote whose body follows the type definitions of its bindings.

use super::{Refusal, Unpickler};
use crate::tpd::{TNodeId, Tree as T};
use crate::typer::quote_type_bindings::arg_variances;
use tasty::defn::PATTERNS;
use tasty::tags::{ANNOTATION, BLOCK, SYNTHETIC, TYPEAPPLY, TYPED, TYPEDEF};
use tasty::{Flags, Kind, NodeId, Symbol, SymbolId, TypeId, View, view};

/// A quote pattern: what it matches, its type bindings, each with whether it is approximated
/// from above (`@fromAbove`), and its spliced type symbols with the types they stand for.
#[derive(Clone)]
pub struct QuotePattern {
    pub body: PatternBody,
    pub bindings: Vec<(SymbolId, bool)>,
    pub spliced: Vec<(SymbolId, TypeId)>,
}

impl QuotePattern {
    /// The pattern of quote `root` without type bindings, of spliced types `spliced`.
    pub fn of(root: TNodeId, spliced: &[(SymbolId, TypeId)]) -> QuotePattern {
        QuotePattern { body: PatternBody::Term(root), bindings: Vec::new(), spliced: spliced.to_vec() }
    }
}

/// The tree of an expression pattern or the type of a type pattern.
#[derive(Clone, Copy)]
pub enum PatternBody {
    Term(TNodeId),
    Type(TypeId),
}

const SHAPE: Refusal = "a quote pattern other than a typed term hole";

impl Unpickler<'_> {
    /// The quote pattern quote body `body` is, if it is one, its spliced type definitions'
    /// symbols `spliced` standing for their types.
    pub fn pattern(
        &mut self,
        body: NodeId,
        spliced: &[(SymbolId, TypeId)],
    ) -> Result<Option<QuotePattern>, Refusal> {
        let (inner, bindings) = self.type_bindings(body)?;
        if bindings.is_empty() && !self.is_hole(inner) {
            return Ok(None);
        }
        let body = PatternBody::Term(self.term(inner)?);
        Ok(Some(QuotePattern { body, bindings, spliced: spliced.to_vec() }))
    }

    /// The type pattern quoted type body `body` is, if it is one: a block of type binding
    /// definitions and a type tree (`'[P]`, dotty's `QuoteMatcher` on type trees).
    pub fn type_pattern(
        &mut self,
        body: NodeId,
        spliced: &[(SymbolId, TypeId)],
    ) -> Result<Option<QuotePattern>, Refusal> {
        let (inner, bindings) = self.type_bindings(body)?;
        if bindings.is_empty() {
            return Ok(None);
        }
        let tpt = self.tpt(inner)?;
        let hole = self.tpd.tpe(tpt);
        self.check(hole)?;
        let hole = self.u.map_type(hole, &mut |u, part| match u.sym_ref(part) {
            Some((None, s)) => spliced.iter().find(|&&(x, _)| x == s).map(|&(_, t)| t),
            _ => None,
        });
        Ok(Some(QuotePattern { body: PatternBody::Type(hole), bindings, spliced: Vec::new() }))
    }

    /// The body of the block at `id` after its type binding definitions, and the bindings
    /// defined; `id` itself without bindings if it is not such a block (dotty's
    /// `instrumentTypeHoles`).
    fn type_bindings(&mut self, id: NodeId) -> Result<(NodeId, Vec<(SymbolId, bool)>), Refusal> {
        let k = self.kids(id);
        let all_bindings = k.len() >= 2
            && k[1..].iter().all(|&s| self.tag(s) == TYPEDEF)
            && k[1..].iter().all(|&s| self.annotation(s, "patternType"));
        if self.tag(id) != BLOCK || !all_bindings {
            return Ok((id, Vec::new()));
        }
        let mut bindings = Vec::new();
        for &def in &k[1..] {
            let View::TypeDef { rhs, .. } = view(self.ast(), def) else { return Err(SHAPE) };
            let sym = self.u.define(Symbol {
                name: self.name(def),
                kind: Kind::Type,
                owner: Some(self.owner),
                flags: Flags::default().with(SYNTHETIC),
                target: None,
                is_extern: false,
                name_kind: self.name_kind(def),
                decls: Vec::new(),
                tree: Some((self.file, def)),
            });
            self.u.unenter(sym);
            let bounds = self.ty(rhs);
            self.u.set_info(sym, bounds);
            bindings.push((sym, self.annotation(def, "fromAbove")));
        }
        Ok((k[0], bindings))
    }

    /// Marks those of `bindings` `@fromAbove` that pattern body `t`, at variance `variance`, binds
    /// in a contravariant position, as `in` of `'{ $l: ZLayer[in, e, out] }`, as dotty's typer
    /// does, whose annotation is not pickled: a type tree with the span of its binding; not the
    /// uses of a `type t` the pattern starts with.
    pub fn mark_from_above(&mut self, t: TNodeId, variance: i8, bindings: &[TNodeId]) -> Result<(), Refusal> {
        if let T::SplicePattern { .. } = self.tpd.tree(t) {
            return Ok(());
        }
        if let &T::AppliedTypeTree { tpt, args } = self.tpd.tree(t) {
            let args = self.tpd.items(args).to_vec();
            let variances = arg_variances(self.u, self.tpd, (tpt, &args), variance);
            for (a, v) in args.into_iter().zip(variances) {
                self.mark_from_above(a, v, bindings)?;
            }
            return self.mark_from_above(tpt, variance, bindings);
        }
        let binding = bindings.iter().find(|&&b| {
            self.tpd.get(t).tpe.and_then(|tpe| self.u.sym_of(tpe)) == self.tpd.sym(b)
                && self.tpd.span(t) == self.tpd.span(b)
        });
        if let Some(sym) = binding.filter(|_| variance == -1).and_then(|&b| self.tpd.sym(b)) {
            self.annotate_from_above(sym)?;
        }
        self.tpd.children(t).into_iter().try_for_each(|c| self.mark_from_above(c, variance, bindings))
    }

    /// Annotates type variable `sym` of a quote pattern `@fromAbove`.
    pub fn annotate_from_above(&mut self, sym: SymbolId) -> Result<(), Refusal> {
        let patterns = self.class_symbol(PATTERNS)?;
        let from_above = self.u.decls_named(patterns, "fromAbove").first().copied();
        self.u.annotate(sym, from_above.ok_or("a library without Patterns.fromAbove")?);
        Ok(())
    }

    /// Whether definition `def` has an annotation of class `Patterns.<name>`.
    pub fn annotation(&mut self, def: NodeId, name: &str) -> bool {
        let View::TypeDef { mods, .. } = view(self.ast(), def) else { return false };
        let annots: Vec<NodeId> = mods.iter().copied().filter(|&m| self.tag(m) == ANNOTATION).collect();
        annots.into_iter().any(|m| {
            let tpe = self.ty(self.kids(m)[0]);
            self.u.class_symbol(tpe).is_some_and(|c| self.is_patterns_member(c, name))
        })
    }

    /// Whether the tree at `id`, possibly ascribed, applies a method named `patternHole` to a
    /// type.
    fn is_hole(&self, id: NodeId) -> bool {
        let id = if self.tag(id) == TYPED { self.kids(id)[0] } else { id };
        self.tag(id) == TYPEAPPLY && self.name(self.ast().deref(self.kids(id)[0])) == "patternHole"
    }

    /// Whether `s` is member `name` of object `scala.quoted.runtime.Patterns`.
    fn is_patterns_member(&self, s: SymbolId, name: &str) -> bool {
        let owner = self.u.symbol(s).owner.map(|o| self.u.full_name(o));
        self.u.symbol(s).name == name && owner.as_deref() == Some(PATTERNS)
    }
}
