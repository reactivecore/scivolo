// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/SyntheticsExtractor.scala
//   compiler/src/dotty/tools/dotc/semanticdb/generated/Synthetic.scala

//! The synthetics of a document: inferred type arguments, implicit arguments and implicit
//! conversions (dotty's `SyntheticsExtractor`).

mod trees;

use super::Extractor;
use crate::semanticdb::proto::Message;
use crate::tpd::{List, TNodeId, Tree};
use names::nme::{
    APPLY, APPLY_DYNAMIC, APPLY_DYNAMIC_NAMED, FLAT_MAP, FOREACH, MAP, SELECT_DYNAMIC, UNAPPLY, UNAPPLY_SEQ,
    UPDATE, UPDATE_DYNAMIC, WITH_FILTER,
};
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;
use syntax::ast::flags::FlagSet;
use tasty::defn::RUNTIME_EXPR;
use tasty::tags::{GIVEN, IMPLICIT};
use tasty::{NameKind, SymbolId};
use trees::{apply_tree, select_tree};

/// The `properties` of an `ApplyTree` of implicit arguments: `SymbolInformation.Property.GIVEN`.
const GIVEN_PROPERTY: i32 = 0x10000;

/// The field numbers of a `Synthetic`.
mod field {
    pub const RANGE: u32 = 1;
    pub const TREE: u32 = 2;
}

/// The method names of a for-comprehension's desugaring.
const FOR_NAMES: [&str; 4] = [MAP, FLAT_MAP, WITH_FILTER, FOREACH];

/// The method names a call may leave out of the source.
const SYNTHETIC_NAMES: [&str; 8] = [APPLY, UPDATE, FOREACH, WITH_FILTER, FLAT_MAP, MAP, UNAPPLY_SEQ, UNAPPLY];

/// The methods of `Dynamic` selections.
const DYNAMIC_NAMES: [&str; 4] = [APPLY_DYNAMIC, APPLY_DYNAMIC_NAMED, SELECT_DYNAMIC, UPDATE_DYNAMIC];

/// The synthetics of a document so far.
pub struct Synthetics<'a> {
    /// The `Synthetic` messages, in the order found.
    pub found: Vec<Message>,
    /// The type applications recorded.
    visited: FxHashSet<TNodeId>,
    /// The flags of the symbols the unit's sources define.
    in_source: &'a FxHashMap<SymbolId, FlagSet>,
}

impl<'a> Synthetics<'a> {
    /// Starts the synthetics of a document of a unit whose sources define the symbols of `in_source`.
    pub fn new(in_source: &'a FxHashMap<SymbolId, FlagSet>) -> Self {
        Synthetics { found: Vec::new(), visited: FxHashSet::default(), in_source }
    }
}

impl Extractor<'_> {
    /// Records the synthetic of type application `t`, then finds the references in it.
    pub fn type_apply(&mut self, t: TNodeId) {
        self.synthetic(t);
        self.traverse_children(t);
    }

    /// Records the synthetic of application `t` if it has one: a type application whose type
    /// arguments the typer inferred, none defined in the sources; an application of implicit or
    /// given arguments the typer found; a call of an implicit conversion or of an `apply` left
    /// out of the source. None for the calls of a for-comprehension (dotty's `tryFindSynthetic`).
    pub fn synthetic(&mut self, t: TNodeId) {
        let span = self.tpd.span(t);
        let in_source = span.exists() && !span.is_in_other_source();
        if !in_source || self.synthetics.visited.contains(&t) || self.is_for_call(t) || self.is_staging(t) {
            return;
        }
        let tree = match *self.tpd.tree(t) {
            Tree::TypeApply { fun, args } if self.has_inferred_args(span, fun, args) => {
                self.synthetics.visited.insert(t);
                let fun = self.type_apply_function(fun);
                let args = self.tpd.items(args).to_vec();
                self.type_apply_tree(fun, &args)
            }
            Tree::Apply { fun, args } if self.are_found_implicits(args) => {
                let fun = Some(self.original_tree(self.tpd.span(fun)));
                let args = self.tpd.items(args).to_vec();
                let args: Vec<_> = args.into_iter().map(|a| self.semantic_tree(a)).collect();
                apply_tree(fun, &args, GIVEN_PROPERTY)
            }
            Tree::Apply { fun, .. } if self.is_conversion(fun) => {
                let fun = self.semantic_tree(fun);
                apply_tree(fun, &[Some(self.original_tree(span))], 0)
            }
            _ => return,
        };
        let mut synthetic = Message::default();
        synthetic.message(field::RANGE, &self.range_of(span).message());
        synthetic.message(field::TREE, &tree);
        self.synthetics.found.push(synthetic);
    }

    /// Determines whether type application `fun[args]` at `span` has type arguments the typer
    /// inferred: a synthetic span with a length, no argument defined in the sources, and not the
    /// type arguments of a parent written with them, of a default getter or of a `Dynamic` call.
    fn has_inferred_args(&self, span: Span, fun: TNodeId, args: List) -> bool {
        let inferred = span.is_synthetic() && span.start() != span.end();
        let in_source =
            |a: &TNodeId| self.tree_symbol(*a).is_some_and(|s| self.synthetics.in_source.contains_key(&s));
        if !inferred || self.tpd.items(args).iter().any(in_source) {
            return false;
        }
        let Tree::Select { qualifier, .. } = *self.tpd.tree(fun) else { return true };
        let written_parent = matches!(*self.tpd.tree(qualifier), Tree::New { tpt }
            if matches!(self.tpd.tree(tpt), Tree::AppliedTypeTree { .. }));
        let default_getter = self
            .tree_symbol(fun)
            .is_some_and(|s| matches!(self.u.symbol(s).name_kind, NameKind::DefaultGetter(_)));
        let dynamic = self
            .tree_symbol(qualifier)
            .is_some_and(|s| DYNAMIC_NAMES.contains(&self.u.symbol(s).name.as_str()));
        !written_parent && !default_getter && !dynamic
    }

    /// Translates function `fun` of inferred type arguments: the qualifier's source and the
    /// method of a selection whose name the source leaves out, else `fun`'s source.
    fn type_apply_function(&mut self, fun: TNodeId) -> Message {
        match *self.tpd.tree(fun) {
            Tree::Select { qualifier, .. } if self.is_left_out(fun, &SYNTHETIC_NAMES) => {
                let qualifier = self.original_tree(self.tpd.span(qualifier));
                let id = self.id_message(fun);
                select_tree(&qualifier, &id)
            }
            _ => self.original_tree(self.tpd.span(fun)),
        }
    }

    /// Determines whether arguments `args` are all given or implicit values found by the typer.
    fn are_found_implicits(&self, args: List) -> bool {
        let args = self.tpd.items(args);
        let found = |&a: &TNodeId| {
            let flags = self.tree_symbol(a).map(|s| self.u.symbol(s).flags);
            flags.is_some_and(|f| f.has(GIVEN) || f.has(IMPLICIT)) && self.tpd.span(a).is_synthetic()
        };
        !args.is_empty() && args.iter().all(found)
    }

    /// Determines whether `fun` is an implicit method or an `apply` the source leaves out.
    fn is_conversion(&self, fun: TNodeId) -> bool {
        let Some(sym) = self.tree_symbol(fun) else { return false };
        let s = self.u.symbol(sym);
        s.flags.has(IMPLICIT) || s.name == APPLY && self.tpd.span(fun).is_synthetic()
    }

    /// Determines whether application `t` calls a method of a for-comprehension's desugaring
    /// (dotty's `isForSynthetic`).
    fn is_for_call(&self, mut t: TNodeId) -> bool {
        while let Tree::Apply { fun, .. } | Tree::TypeApply { fun, .. } = *self.tpd.tree(t) {
            t = fun;
        }
        matches!(self.tpd.tree(t), Tree::Select { .. }) && self.is_left_out(t, &FOR_NAMES)
    }

    /// Determines whether selection `t` has one of names `names` and the span of its qualifier.
    fn is_left_out(&self, t: TNodeId, names: &[&str]) -> bool {
        let Tree::Select { qualifier, name } = *self.tpd.tree(t) else { return false };
        let same = self.tpd.span(t).to_synthetic() == self.tpd.span(qualifier).to_synthetic();
        same && names.contains(&self.names.text(name.name))
    }

    /// Determines whether application `t` calls `quote` or `splice` of `scala.quoted.runtime.Expr`
    /// for a quote `'{ e }` or a splice `${ e }`, which dotty keeps as `Quote` and `Splice` trees.
    fn is_staging(&self, t: TNodeId) -> bool {
        let owner = self.tree_symbol(t).and_then(|s| self.u.symbol(s).owner);
        owner.is_some_and(|o| self.u.has_full_name(o, RUNTIME_EXPR))
    }
}
