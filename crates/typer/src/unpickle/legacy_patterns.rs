// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/quoted/QuotePatterns.scala
//   compiler/src/dotty/tools/dotc/core/tasty/TreeUnpickler.scala
//! Quote patterns as TASTy before 3.5 holds them (dotty's `QuotePatterns.decode`): the extractor
//! `quotes.asInstanceOf[QuoteMatching].TypeMatch.unapply[Bindings, Results](using
//! Type.of[{ @patternType type t; Shape[t] }](quotes))(t$given1, x1, ...)`, read as the quote
//! pattern `'[Shape[t]]` with its type variables and the givens and splice patterns they bind.

use super::{Refusal, Unpickler};
use crate::tpd::{TNodeId, Tree as T};
use tasty::tags::{SHAREDterm, TYPEDEF};
use tasty::{NodeId, SymbolId, Type, TypeId};

const SHAPE: Refusal = "a quote pattern of another shape read from TASTy";

/// The matchers of `QuoteMatching` whose `unapply` an encoded quote pattern calls.
const MATCHERS: [&str; 2] = ["ExprMatch", "TypeMatch"];

impl Unpickler<'_> {
    /// Makes the type variables of the shape of encoded quote pattern `id`, an `UNAPPLY` of
    /// extractor `fun`, stand for those of the same name its type arguments bind (Scala 3.3.1
    /// lists those of an infix pattern `'[t *: ts]` in another order), before its shape is read;
    /// `false` if `fun` is not the extractor of a quote pattern.
    pub fn alias_pattern_types(&mut self, id: NodeId, fun: TNodeId) -> Result<bool, Refusal> {
        let Some(bindings) = self.encoded_bindings(fun) else { return Ok(false) };
        let mut todo: Vec<NodeId> = self.kids(id)[1..].to_vec();
        let mut defs = Vec::new();
        while let Some(n) = todo.pop() {
            let n = if self.tag(n) == SHAREDterm { self.ast().deref(n) } else { n };
            if self.tag(n) == TYPEDEF && self.annotation(n, "patternType") {
                defs.push(n);
            }
            todo.extend(self.kids(n).into_iter().rev());
        }
        if defs.len() != bindings.len() {
            return Err(SHAPE);
        }
        let bound: Vec<SymbolId> =
            bindings.iter().map(|&b| self.tpd.sym(b).ok_or(SHAPE)).collect::<Result<_, _>>()?;
        for def in defs {
            let name = self.name(def);
            let &s = bound.iter().find(|&&s| self.u.symbol(s).name == name).ok_or(SHAPE)?;
            self.u.enter_tree_alias((self.file, def), s);
            if self.annotation(def, "fromAbove") {
                self.annotate_from_above(s)?;
            }
        }
        Ok(true)
    }

    /// The quote pattern `UnApply` of extractor `fun` with `implicits` and `patterns` encodes.
    pub fn decoded_pattern(
        &mut self,
        fun: TNodeId,
        implicits: &[TNodeId],
        patterns: &[TNodeId],
    ) -> Result<T, Refusal> {
        let bindings = self.encoded_bindings(fun).ok_or(SHAPE)?;
        let quotes = self.quotes_of(fun).ok_or(SHAPE)?;
        let shape = match implicits {
            [quoted] => self.shape(*quoted).ok_or(SHAPE)?,
            _ => return Err(SHAPE),
        };
        let body = match *self.tpd.tree(shape) {
            T::Block { stats, expr }
                if self.tpd.items(stats).iter().all(|&s| self.is_binding(s, &bindings)) =>
            {
                expr
            }
            _ => shape,
        };
        let mut holes = self.splice_patterns(patterns)?.into_iter();
        self.fill_holes(body, &mut holes)?;
        if holes.next().is_some() {
            return Err(SHAPE);
        }
        let bindings = self.tpd.list(&bindings);
        Ok(T::QuotePattern { bindings, body, quotes })
    }

    /// The type variables the type arguments of extractor `fun` bind, if it is the `unapply` of
    /// a matcher of `QuoteMatching` (dotty's `unrollHkNestedPairsTypeTree`).
    fn encoded_bindings(&self, fun: TNodeId) -> Option<Vec<TNodeId>> {
        let T::TypeApply { fun: sel, args } = *self.tpd.tree(fun) else { return None };
        let T::Select { qualifier: matcher, name } = *self.tpd.tree(sel) else { return None };
        let T::Select { name: m, .. } = *self.tpd.tree(matcher) else { return None };
        if self.names.text(name.name) != "unapply" || !MATCHERS.contains(&self.names.text(m.name)) {
            return None;
        }
        self.quotes_of(fun)?;
        let &[bindings, _] = self.tpd.items(args) else { return None };
        Some(self.unrolled(bindings))
    }

    /// The type trees of nested pairs or tuple `t`.
    fn unrolled(&self, t: TNodeId) -> Vec<TNodeId> {
        let T::AppliedTypeTree { tpt, args } = *self.tpd.tree(t) else { return Vec::new() };
        let args = self.tpd.items(args);
        let tuple = self.tpd.sym(tpt).map(|s| self.u.full_name(s));
        match args {
            _ if tuple
                .is_some_and(|n| n.strip_prefix("scala.Tuple").is_some_and(|d| d.parse::<u8>().is_ok())) =>
            {
                args.to_vec()
            }
            &[head, tail] => std::iter::once(head).chain(self.unrolled(tail)).collect(),
            _ => Vec::new(),
        }
    }

    /// The `Quotes` the extractor `fun` is selected from (`quotes.asInstanceOf[QuoteMatching]`).
    fn quotes_of(&self, fun: TNodeId) -> Option<TNodeId> {
        let T::TypeApply { fun: sel, .. } = *self.tpd.tree(fun) else { return None };
        let T::Select { qualifier: matcher, .. } = *self.tpd.tree(sel) else { return None };
        let T::Select { qualifier: cast, .. } = *self.tpd.tree(matcher) else { return None };
        let T::TypeApply { fun: as_instance, .. } = *self.tpd.tree(cast) else { return None };
        let T::Select { qualifier, .. } = *self.tpd.tree(as_instance) else { return None };
        Some(qualifier)
    }

    /// The shape quoted by implicit argument `quoted`: `'{ shape }.apply(quotes)` or
    /// `Type.of[shape](quotes)`.
    fn shape(&self, quoted: TNodeId) -> Option<TNodeId> {
        let T::Apply { fun, .. } = *self.tpd.tree(quoted) else { return None };
        let quote = match *self.tpd.tree(fun) {
            T::Select { qualifier, .. } => qualifier,
            T::TypeApply { args, .. } => return self.tpd.items(args).first().copied(),
            _ => return None,
        };
        let T::Apply { args, .. } = *self.tpd.tree(quote) else { return None };
        self.tpd.items(args).first().copied()
    }

    /// Whether statement `s` defines one of type variables `bindings`.
    fn is_binding(&self, s: TNodeId, bindings: &[TNodeId]) -> bool {
        let sym = self.tpd.sym(s);
        matches!(self.tpd.tree(s), T::TypeDef { .. }) && bindings.iter().any(|&b| self.tpd.sym(b) == sym)
    }

    /// The patterns of tuple pattern `patterns` but the givens of the type variables.
    fn splice_patterns(&self, patterns: &[TNodeId]) -> Result<Vec<TNodeId>, Refusal> {
        let &[tuple] = patterns else { return Err(SHAPE) };
        let tuple = match *self.tpd.tree(tuple) {
            T::Typed { expr, .. } => expr,
            _ => tuple,
        };
        let all = match *self.tpd.tree(tuple) {
            T::UnApply { patterns, .. } => self.tpd.items(patterns).to_vec(),
            T::Ident { .. } => Vec::new(),
            _ => return Err(SHAPE),
        };
        let is_given = |p: TNodeId| {
            matches!(self.tpd.tree(p), T::Bind { .. })
                && self.tpd.sym(p).is_some_and(|s| self.is_pattern_given(s))
        };
        Ok(all.into_iter().filter(|&p| !is_given(p)).collect())
    }

    /// Records pattern variable `sym: Type[t]` of type `info`, if it is the given of type
    /// variable `t` an encoded quote pattern binds, as the given of `t`.
    pub fn note_pattern_given(&mut self, sym: SymbolId, info: TypeId) {
        if !self.is_pattern_given(sym) {
            return;
        }
        let Type::Applied(tycon, args) = *self.u.ty(info) else { return };
        let is_type = self.u.is_class_named(tycon, tasty::defn::QUOTED_TYPE);
        if let (true, Some(&arg)) = (is_type, self.u.types_of(args).first())
            && let Some((None, t)) = self.u.sym_ref(arg)
        {
            self.tpd.set_pattern_given(t, sym);
        }
    }

    /// Whether pattern variable `s` is the given of a type variable, named `t$givenN` (dotty's
    /// `PatMatGivenVarName`).
    pub fn is_pattern_given(&self, s: SymbolId) -> bool {
        self.u.symbol(s).name_kind.separator() == Some(names::name_kinds::PAT_MAT_GIVEN_VAR)
    }

    /// Replaces each `patternHole[T]` under `t` by a splice pattern of the next of `holes`.
    fn fill_holes(&mut self, t: TNodeId, holes: &mut impl Iterator<Item = TNodeId>) -> Result<(), Refusal> {
        if let T::TypeApply { fun, .. } = *self.tpd.tree(t)
            && self.tpd.sym(fun).is_some_and(|s| self.u.symbol(s).name.ends_with("Hole"))
        {
            if self.tpd.sym(fun).is_some_and(|s| self.u.symbol(s).name != "patternHole") {
                return Err("a higher-order hole of a quote pattern read from TASTy");
            }
            let body = holes.next().ok_or(SHAPE)?;
            let (typeargs, args) = (self.tpd.list(&[]), self.tpd.list(&[]));
            self.tpd.get_mut(t).tree = T::SplicePattern { body, typeargs, args };
            return Ok(());
        }
        for c in self.tpd.children(t).to_vec() {
            self.fill_holes(c, holes)?;
        }
        Ok(())
    }
}
