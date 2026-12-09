//! Typed trees: dotty's `tpd` trees in an arena per unit, each node with its type and, for
//! references and definitions, its symbol.

mod build;
mod children;
mod context_params;
mod envelope;
mod for_maps;
mod format_views;
mod info;
mod inlined_copies;
mod mirror_methods;
pub mod print;
mod queries;
mod slots;
mod tagged;
mod tree;
mod tree_type_map;
mod type_trees;
mod walk;

pub use build::{Build, constant_of, constant_type_of};
pub use children::{Children, MapChild, TryMapChild, map_children, try_map_children};
pub use format_views::{FormatView, Target};
pub use info::{Template, context_result_count, lub_of};
pub use slots::Slot;
pub use tagged::{TaggedType, tagged_type};
pub use tree::{Clauses, Field, List, MatchKind, TNodeId, Tree};
pub use tree_type_map::TreeTypeMap;
pub use walk::{Leave, Visit, Walk, traverse, traverse_up};

use crate::typer::Refusal;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::Span;
use tasty::{SymbolId, TypeId};

/// The spare room `Tpd::shrink` keeps: one part in this many of the length.
const SPARE_PART: usize = 16;

pub struct Node {
    pub tree: Tree,
    pub span: Span,
    /// `None` for trees without a type: `Template`, `CaseDef`, `Import`.
    pub tpe: Option<TypeId>,
    pub sym: Option<SymbolId>,
}

#[derive(Default)]
pub struct Tpd {
    nodes: Vec<Node>,
    lists: Vec<TNodeId>,
    clauses: Vec<List>,
    trailing_maps: FxHashSet<TNodeId>,
    tupling_maps: FxHashSet<TNodeId>,
    backquoted: FxHashSet<TNodeId>,
    synthetic_units: FxHashSet<TNodeId>,
    spliced_in_call: FxHashSet<TNodeId>,
    anon_mirrors: FxHashMap<SymbolId, AnonMirror>,
    mirror_methods: FxHashMap<SymbolId, Option<SymbolId>>,
    quote_tags: FxHashMap<TNodeId, Vec<(TypeId, TypeId)>>,
    format_views: FxHashMap<TNodeId, Vec<(Target, FormatView)>>,
    pattern_givens: FxHashMap<SymbolId, SymbolId>,
    /// The number of each context closure parameter named after its expected type's parameter.
    context_params: FxHashMap<SymbolId, u32>,
    annotations: FxHashMap<SymbolId, Vec<TNodeId>>,
    /// The annotation trees of the sealed classes defined in quotes, with their `@Child`s.
    quote_annotations: FxHashMap<SymbolId, Vec<TNodeId>>,
    inlined_copies: inlined_copies::InlinedCopies,
    /// The annotation trees the compiler adds, which no source writes.
    internal_annotations: FxHashSet<TNodeId>,
    copies: FxHashMap<TNodeId, TNodeId>,
    read_from: FxHashMap<TNodeId, SymbolId>,
    /// The annotation tree of each annotated type an annotated expression `e: @a(args)` gave;
    /// `None` for one that several trees gave.
    type_annotations: FxHashMap<TypeId, Option<TNodeId>>,
    /// The annotation tree of each type tree an annotated expression gave.
    tpt_annotations: FxHashMap<TNodeId, TNodeId>,
    /// The type trees whose type is pickled anew, not shared.
    fresh_types: FxHashSet<TNodeId>,
    /// The span of the annotation of each type tree whose annotated type has no annotation tree.
    annotation_spans: FxHashMap<TNodeId, Span>,
    /// The type with capture-set annotations of each inferred type tree whose type lost them.
    captured_types: FxHashMap<TNodeId, TypeId>,
    /// The type with its packages as references through the path before them, as dotty's
    /// quotes see it, of each reference to an inline argument written as such a path.
    path_types: FxHashMap<TNodeId, TypeId>,
    /// For each extractor pattern against a tuple, which of its patterns' type trees gave the
    /// tuple's element types.
    selector_patterns: FxHashMap<TNodeId, Vec<bool>>,
    /// Each annotation tree of a library's annotated type read, or why it was not.
    library_annotations: FxHashMap<tasty::AnnotationTree, Result<TNodeId, Refusal>>,
    /// How many trees of `spanless_type_tree` wait for a span.
    spanless: usize,
}

/// What an anonymous class the typer made for a mirror becomes (dotty's
/// `ExtendsSumOrProductMirror` attachment).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum AnonMirror {
    Product,
    Sum,
}

impl Tpd {
    /// How many trees the arena holds.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Shrinks the capacity of the trees, lists and clauses to their length and a `SPARE_PART`
    /// of it, for the trees a later phase adds.
    pub fn shrink(&mut self) {
        self.nodes.shrink_to(self.nodes.len() + self.nodes.len() / SPARE_PART);
        self.lists.shrink_to(self.lists.len() + self.lists.len() / SPARE_PART);
        self.clauses.shrink_to(self.clauses.len() + self.clauses.len() / SPARE_PART);
    }

    pub fn get(&self, id: TNodeId) -> &Node {
        &self.nodes[id.index()]
    }

    pub fn get_mut(&mut self, id: TNodeId) -> &mut Node {
        &mut self.nodes[id.index()]
    }

    pub fn tree(&self, id: TNodeId) -> &Tree {
        &self.get(id).tree
    }

    /// The type of `id`, which must be a term or type tree.
    pub fn tpe(&self, id: TNodeId) -> TypeId {
        self.get(id).tpe.expect("a typed tree")
    }

    pub fn sym(&self, id: TNodeId) -> Option<SymbolId> {
        self.get(id).sym
    }

    pub fn span(&self, id: TNodeId) -> Span {
        self.get(id).span
    }

    pub fn list(&mut self, items: &[TNodeId]) -> List {
        let start = self.lists.len();
        self.lists.extend_from_slice(items);
        List::new(start, items.len())
    }

    pub fn items(&self, l: List) -> &[TNodeId] {
        &self.lists[l.range()]
    }

    pub fn clauses(&mut self, items: &[List]) -> Clauses {
        let start = self.clauses.len();
        self.clauses.extend_from_slice(items);
        Clauses::new(start, items.len())
    }

    pub fn clause_items(&self, c: Clauses) -> &[List] {
        &self.clauses[c.range()]
    }

    /// Marks `id`, a pattern identifier written in back-quotes (dotty's `Backquoted`).
    pub fn mark_backquoted(&mut self, id: TNodeId) {
        self.backquoted.insert(id);
    }

    pub fn is_backquoted(&self, id: TNodeId) -> bool {
        self.backquoted.contains(&id)
    }

    /// Marks `id`, the `()` of a value discarded to `Unit` (dotty's `SyntheticUnit`).
    pub fn mark_synthetic_unit(&mut self, id: TNodeId) {
        self.synthetic_units.insert(id);
    }

    pub fn is_synthetic_unit(&self, id: TNodeId) -> bool {
        self.synthetic_units.contains(&id)
    }

    /// Marks `id`, a macro's result made in the call's source (by reflection, or an argument of
    /// the call), with the span of the splice in the macro's source: dotty's tree of the call's
    /// source at the splice's offsets.
    pub fn mark_spliced_in_call(&mut self, id: TNodeId) {
        self.spliced_in_call.insert(id);
    }

    /// Gives macro result `id` the span `splice` of its splice; tells whether it was made in the
    /// call's source and the splice is in another, so that `mark_spliced_in_call` applies.
    pub fn respan_macro_result(&mut self, id: TNodeId, splice: Span) -> bool {
        let made_in_call = !self.span(id).is_in_other_source() && splice.is_in_other_source();
        self.get_mut(id).span = splice;
        made_in_call
    }

    /// Tells whether `id` is a macro's result marked by `mark_spliced_in_call`.
    pub fn is_spliced_in_call(&self, id: TNodeId) -> bool {
        self.spliced_in_call.contains(&id)
    }

    /// Gives `copy` the marks of tree `t`: trailing or tupling map, back-quoted, synthetic unit,
    /// spliced in the call, and its path type if `copy` has `t`'s type.
    pub fn copy_marks(&mut self, t: TNodeId, copy: TNodeId) {
        let marks = [
            &mut self.trailing_maps,
            &mut self.tupling_maps,
            &mut self.backquoted,
            &mut self.synthetic_units,
            &mut self.spliced_in_call,
        ];
        for marked in marks {
            if marked.contains(&t) {
                marked.insert(copy);
            }
        }
        if let Some(&path) = self.path_types.get(&t).filter(|_| self.get(t).tpe == self.get(copy).tpe) {
            self.path_types.insert(copy, path);
        }
    }

    /// Marks anonymous class `class` as a mirror of kind `kind`.
    pub fn mark_anon_mirror(&mut self, class: SymbolId, kind: AnonMirror) {
        self.anon_mirrors.insert(class, kind);
    }

    pub fn anon_mirror(&self, class: SymbolId) -> Option<AnonMirror> {
        self.anon_mirrors.get(&class).copied()
    }

    /// Records for quote `quote` the given `Type[T]` of each type `T` of an outer level it refers
    /// to, `T` as `TaggedType::tpe`.
    pub fn set_quote_tags(&mut self, quote: TNodeId, tags: Vec<(TypeId, TypeId)>) {
        self.quote_tags.insert(quote, tags);
    }

    /// The types of an outer level quote `quote` refers to, each with the path of its `Type[T]`.
    pub fn quote_tags(&self, quote: TNodeId) -> &[(TypeId, TypeId)] {
        self.quote_tags.get(&quote).map_or(&[], Vec::as_slice)
    }

    /// Records `given`, the given `Type[t]` the encoded quote pattern binds for its type variable `t`.
    pub fn set_pattern_given(&mut self, t: SymbolId, given: SymbolId) {
        self.pattern_givens.insert(t, given);
    }

    /// The given `Type[t]` of quote pattern type variable `t`.
    pub fn pattern_given(&self, t: SymbolId) -> Option<SymbolId> {
        self.pattern_givens.get(&t).copied()
    }

    /// Lists the givens `Type[t]` recorded for quote pattern type variables.
    pub fn pattern_givens(&self) -> impl Iterator<Item = SymbolId> + '_ {
        self.pattern_givens.values().copied()
    }

    /// Records annotation tree `annot` of definition `sym`, which a phase made.
    pub fn annotate(&mut self, sym: SymbolId, annot: TNodeId) {
        self.annotations.entry(sym).or_default().push(annot);
    }

    /// Records annotation tree `annot` of definition `sym`, which the compiler adds.
    pub fn annotate_internal(&mut self, sym: SymbolId, annot: TNodeId) {
        self.annotate(sym, annot);
        self.internal_annotations.insert(annot);
    }

    /// Tells whether the compiler added annotation tree `annot`.
    pub fn is_internal_annotation(&self, annot: TNodeId) -> bool {
        self.internal_annotations.contains(&annot)
    }

    /// Records `t` as a tree read from the TASTy of library definition `sym`.
    pub fn mark_read_from(&mut self, t: TNodeId, sym: SymbolId) {
        self.read_from.insert(t, sym);
    }

    /// The library definition from whose TASTy `t` was read, if marked.
    pub fn read_from(&self, t: TNodeId) -> Option<SymbolId> {
        self.read_from.get(&t).copied()
    }

    /// The annotation trees phases recorded for definition `sym`.
    pub fn annotations(&self, sym: SymbolId) -> &[TNodeId] {
        self.annotations.get(&sym).map_or(&[], Vec::as_slice)
    }

    /// Records `annots` as the annotation trees quotes pickle for sealed class `sym`.
    pub fn set_quote_annotations(&mut self, sym: SymbolId, annots: Vec<TNodeId>) {
        self.quote_annotations.insert(sym, annots);
    }

    /// The annotation trees quotes pickle for sealed class `sym`, if recorded.
    pub fn quote_annotations(&self, sym: SymbolId) -> Option<&[TNodeId]> {
        self.quote_annotations.get(&sym).map(Vec::as_slice)
    }

    /// Records `annot` as the annotation tree of annotated type `annotated` and of type tree `tpt`.
    pub fn set_type_annotation(&mut self, annotated: TypeId, annot: TNodeId, tpt: TNodeId) {
        self.tpt_annotations.insert(tpt, annot);
        let tree = self.type_annotations.entry(annotated).or_insert(Some(annot));
        if *tree != Some(annot) {
            *tree = None;
        }
    }

    /// The annotation tree of annotated type `annotated`: `Some(None)` if several annotated
    /// expressions gave it, `None` if none did.
    pub fn type_annotation(&self, annotated: TypeId) -> Option<Option<TNodeId>> {
        self.type_annotations.get(&annotated).copied()
    }

    /// Records `read`, annotation tree `tree` of a library's annotated type read into a typed tree
    /// or why it was not.
    pub fn set_library_annotation(&mut self, tree: tasty::AnnotationTree, read: Result<TNodeId, Refusal>) {
        self.library_annotations.insert(tree, read);
    }

    /// Annotation tree `tree` of a library's annotated type as read, `None` if not read yet.
    pub fn library_annotation(&self, tree: tasty::AnnotationTree) -> Option<Result<TNodeId, Refusal>> {
        self.library_annotations.get(&tree).copied()
    }

    /// The annotation tree of the type of type tree `tpt`, if an annotated expression gave it.
    pub fn tpt_annotation(&self, tpt: TNodeId) -> Option<TNodeId> {
        self.tpt_annotations.get(&tpt).copied()
    }

    /// Records `captured`, a type with capture-set annotations, as the type inferred type tree
    /// `tpt` has before they are dropped.
    pub fn set_captured_type(&mut self, tpt: TNodeId, captured: TypeId) {
        self.captured_types.insert(tpt, captured);
    }

    /// The type with capture-set annotations inferred type tree `tpt` has, if recorded.
    pub fn captured_type(&self, tpt: TNodeId) -> Option<TypeId> {
        self.captured_types.get(&tpt).copied()
    }

    /// Records `path`, the type of `t` with the packages of its path as references through it.
    pub fn set_path_type(&mut self, t: TNodeId, path: TypeId) {
        self.path_types.insert(t, path);
    }

    /// The type of `t` with the packages of its path as references through it, if recorded for
    /// `t` or for the argument inlined from outside it wraps.
    pub fn path_type(&self, t: TNodeId) -> Option<TypeId> {
        match *self.tree(t) {
            Tree::Inlined { call: None, bindings, expansion }
                if bindings.is_empty() && self.get(expansion).tpe == self.get(t).tpe =>
            {
                self.path_type(expansion)
            }
            _ => self.path_types.get(&t).copied(),
        }
    }

    /// Records which patterns of extractor pattern `unapply` had their type trees typed again for
    /// the element types of the tuple it matches (`given[i]` for the `i`th pattern).
    pub fn set_selector_patterns(&mut self, unapply: TNodeId, given: Vec<bool>) {
        self.selector_patterns.insert(unapply, given);
    }

    /// Which patterns of extractor pattern `unapply` gave the element types of the tuple it
    /// matches, if any did.
    pub fn selector_patterns(&self, unapply: TNodeId) -> Option<&[bool]> {
        self.selector_patterns.get(&unapply).map(Vec::as_slice)
    }

    /// Marks `copy` as a copy of `of` that is one tree with it in dotty's.
    pub fn mark_copy(&mut self, copy: TNodeId, of: TNodeId) {
        self.copies.insert(copy, self.copy_of(of).unwrap_or(of));
    }

    /// Marks `copy` of `t` as a copy that is one tree with it if it is `t` unchanged: of its kind,
    /// type, symbol and span, its children such copies of `t`'s (dotty's `TreeTypeMap` keeping a
    /// tree it maps to itself).
    pub fn mark_if_unchanged(&mut self, t: TNodeId, copy: TNodeId) {
        let (a, b) = (self.get(t), self.get(copy));
        let same = std::mem::discriminant(&a.tree) == std::mem::discriminant(&b.tree)
            && (a.tpe, a.sym, a.span) == (b.tpe, b.sym, b.span);
        let (ts, cs) = (self.children(t), self.children(copy));
        let leaf_same = !ts.is_empty() || a.tree == b.tree;
        let children_same = ts.len() == cs.len()
            && ts.iter().zip(cs.iter()).all(|(&o, &c)| self.copy_of(c) == Some(self.copy_of(o).unwrap_or(o)));
        if same && leaf_same && children_same {
            self.mark_copy(copy, t);
        }
    }

    /// The tree `id` is a copy of, if marked one.
    pub fn copy_of(&self, id: TNodeId) -> Option<TNodeId> {
        self.copies.get(&id).copied()
    }
}
