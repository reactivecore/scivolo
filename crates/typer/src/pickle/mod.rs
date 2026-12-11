// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/core/tasty/TreePickler.scala
//   compiler/src/dotty/tools/dotc/quoted/PickledQuotes.scala
//! dotty's `TreePickler` and `PositionPickler` over typed trees, for the TASTy of quotes.

mod annotated;
mod annotation_origins;
mod applies;
mod capture_refs;
mod cases;
mod closure_formals;
mod comments;
mod constructor_params;
mod context_results;
mod defs;
mod dropped_annotations;
mod inferred_captures;
mod kept_annotations;
mod library_annotations;
mod member_tpts;
mod names;
mod native_interop;
mod packages;
mod positions;
mod quote_source;
mod quotes;
mod refs;
mod repeated_accessor_params;
mod retaining;
mod selects;
mod setter_params;
mod sharing;
mod signed_names;
mod super_accessor_defs;
mod super_accessor_infos;
mod super_accessors;
mod super_param_aliases;
mod templates;
mod trees;
mod types;
mod unit;
mod variances;

pub use kept_annotations::post_typer_annotations;
pub use quote_source::QuoteSource;
pub use super_param_aliases::super_param_aliases;
pub use unit::{FileAttributes, FileFacts, Pickled, pickle_file};

use super_accessors::Accessors;
use unit::File;

use crate::tpd::{TNodeId, Tpd};
use crate::unpickle::QuoteHole;
use rustc_hash::{FxHashMap, FxHashSet};
use std::cell::Cell;
use syntax::ast::Span;
use syntax::names::Names;
use tasty::write::{Addr, Name, Pickler, TreeBuffer};
use tasty::{Binder, NameId, SymbolId, TypeId, Universe};

pub use crate::Refusal;

/// Why a tree of an error type is not pickled.
pub const ERROR_TYPE: Refusal = Refusal::internal("an error type");

pub struct TreePickler<'a> {
    u: &'a mut Universe,
    tpd: &'a Tpd,
    names: &'a Names,
    pickler: Pickler,
    buf: TreeBuffer,
    /// The address of each type pickled, by its sharing key (`sharing::key`).
    types: FxHashMap<Vec<u8>, Addr>,
    keys: FxHashMap<TypeId, Vec<u8>>,
    /// Whether the buffer is a scratch one that a sharing key is written to.
    keying: bool,
    binders: FxHashMap<Binder, Addr>,
    /// The parameter names of each binder pickled.
    params: FxHashMap<Binder, Vec<NameId>>,
    holes: FxHashMap<TNodeId, (u32, Vec<TNodeId>)>,
    /// The definitions of the quote: their addresses, `None` until pickled (dotty's `symRefs`).
    defs: FxHashMap<SymbolId, Option<Addr>>,
    /// The references to definitions not pickled yet (dotty's `forwardSymRefs`).
    forward: FxHashMap<SymbolId, Vec<Addr>>,
    /// The trees that are one tree in dotty's, by the tree pickled first: the class of a module
    /// val's `new` its type's.
    shared: FxHashMap<TNodeId, TNodeId>,
    /// The trees pickled anew where pickled before, each with the definition whose annotation it
    /// is in: the calls of a parameter's or setter's annotation that its field has too.
    anew: FxHashMap<TNodeId, SymbolId>,
    /// The key of each tree pickled anew, by that definition and the tree.
    anew_at: FxHashMap<(SymbolId, TNodeId), u32>,
    /// The references to a self pickled as `C.this`, the class name after their tag.
    self_refs: FxHashSet<TNodeId>,
    /// The type tree of each parameter pickled, a type parameter's bounds.
    param_tpts: FxHashMap<SymbolId, TNodeId>,
    /// The type of each synthetic type tree pickled with the capture-set annotations its
    /// definition's info has (`retaining::keep_captures`), and of each inferred one with the
    /// typer's type with its capture sets emptied (`inferred_captures`).
    kept_captures: FxHashMap<TNodeId, TypeId>,
    /// The class of the definition of each such synthetic type tree, whose `this` its capture
    /// sets may name.
    capture_classes: FxHashMap<TNodeId, SymbolId>,
    /// The overriding definition of each inferred type tree kept as it is, whose parameters its
    /// capture sets may name.
    capture_defs: FxHashMap<TNodeId, SymbolId>,
    /// The class of the super accessor pickled now, whose `this` its type's capture sets may name.
    accessor_class: Option<SymbolId>,
    /// The class of each super accessor's member, by accessor.
    accessor_owners: FxHashMap<SymbolId, SymbolId>,
    /// The prefix and class the types of the annotation trees of the super accessor pickled now
    /// are seen from, and of the annotation tree pickled now (dotty's `Annotation.mapWith`).
    accessor_seen: Option<(TypeId, SymbolId)>,
    annotation_seen: Option<(TypeId, SymbolId)>,
    /// The class whose parent calls are pickled now, where its parameters are the constructor's.
    parents_of: Option<SymbolId>,
    /// Whether the source version keeps capture-set annotations as types (dotty's
    /// `enablesCompactAnnotation`).
    compact_annotations: bool,
    /// The file pickled, `None` for a quote.
    file: Option<&'a File<'a>>,
    /// The inline calls pickled as references to a class, without their parts.
    call_traces: FxHashSet<TNodeId>,
    /// The documented definitions pickled, by tree key, with their doc comment's span.
    doc_comments: Vec<(u32, Span)>,
    /// The parameters of the methods pickled, by the binder of their method's type.
    method_binders: FxHashMap<Binder, Vec<SymbolId>>,
    /// The binders of the method types and type lambdas being pickled.
    open: Vec<Binder>,
    /// The super accessor each super call of a trait selects instead.
    super_calls: FxHashMap<TNodeId, SymbolId>,
    /// The name of each super accessor, and the class and name of those pickled.
    accessor_names: FxHashMap<SymbolId, Name>,
    /// The target name of each super accessor of a member with one.
    accessor_targets: FxHashMap<SymbolId, Name>,
    /// The span of each super accessor's definition, its call's point, and the point of its
    /// member's definition if pickled.
    accessor_spans: FxHashMap<SymbolId, (Span, Span)>,
    /// The trees of each term parameter and of the result type of each super accessor's member,
    /// if defined in the unit.
    accessor_tpts: FxHashMap<SymbolId, Vec<Vec<TNodeId>>>,
    /// The trees pickled that have no node, by the id they are registered under, their spans, and
    /// the node whose position theirs follows if not the node pickled next.
    synthetic: Vec<(u32, Span, Option<TNodeId>)>,
    accessors: Accessors,
    /// The type tree pickled now and the annotations its type has pickled: the tree ids of their
    /// `Apply` and `New`, and their span.
    type_tree: Option<TNodeId>,
    annots: Vec<(u32, u32, Span)>,
    /// The type trees of the case patterns, typed patterns and pattern variables enclosing the
    /// tree pickled now, or of the member of the super accessor pickled now, outermost first.
    typed_tpts: Vec<Vec<TNodeId>>,
    /// The annotated types pickled in the innermost of `typed_tpts`, each with the number of its
    /// occurrences pickled.
    tpt_uses: FxHashMap<TypeId, usize>,
    /// The type trees of the member of the super accessor parameter or result pickled now.
    member_tpts: Vec<TNodeId>,
    /// The span of the innermost tree with one whose pickling was refused.
    refused_at: Option<Span>,
    /// The definitions enclosing the tree pickled, outermost first.
    open_defs: Vec<SymbolId>,
    /// The closure methods whose inferred result types mark their parameters too.
    curried_closures: FxHashSet<SymbolId>,
    /// The span of the definition whose type tree is looked at.
    def_span: Span,
    /// The spans of inferred type trees of closure definitions, their definitions'.
    tpt_spans: FxHashMap<TNodeId, Span>,
    /// The `@declared` marks of closure parameter types.
    declared: closure_formals::DeclaredMarks,
    /// The selector of the match whose case is pickled next, and of the pattern pickled now.
    scrutinee: Option<TNodeId>,
    pattern_selector: Option<TNodeId>,
    /// The annotation trees pickled in types, in order (dotty's `typeAnnots`).
    type_annots: Vec<TNodeId>,
    /// The annotation trees of the type trees that gave the element types of the tuple the
    /// extractor pickled now matches, while its extractor and type are pickled.
    selector_annots: Vec<TNodeId>,
    root: TNodeId,
    /// The definitions of `root`, collected at the first inferred type of several annotation trees.
    origins: Option<annotation_origins::AnnotationOrigins>,
    /// Whether the type keyed has an annotation tree told by the type tree pickled.
    keyed_by_place: bool,
    /// Whether the type keyed has an annotation tree of the pattern type trees enclosing it.
    keyed_by_tpt: bool,
    /// The types of `keys` keyed with an annotation tree of the pattern type trees enclosing them.
    tpt_keyed: Vec<TypeId>,
    /// Whether the type pickled is a path read from TASTy (`sharing::tasty_package_this`).
    tasty_this: bool,
    /// The library annotation tree a refusal needs read first.
    unread: Option<tasty::AnnotationTree>,
    /// The repeated parameters of inline accessors and their type trees' `<repeated>[T]` types.
    repeated_params: repeated_accessor_params::RepeatedParams,
}

/// The TASTy of quote `root`, `holes` its term holes, without positions (dotty's `pickleQuote`).
pub fn pickle_quote(
    cx: (&mut Universe, &Tpd, &Names),
    root: TNodeId,
    holes: &[QuoteHole],
) -> Result<Vec<u8>, Refusal> {
    let unread = Cell::new(None);
    pickle(cx, root, holes, (None, None), &unread).map(|(bytes, _)| bytes).map_err(|(_, r)| r)
}

/// The TASTy of quote `root` of `source`, `holes` its term holes, with positions. The library
/// annotation trees of annotated types pickled are read on demand, the quote pickled again after
/// each.
pub fn pickle_positioned_quote(
    (u, tpd, names): (&mut Universe, &mut Tpd, &mut Names),
    root: TNodeId,
    holes: &[QuoteHole],
    source: &QuoteSource,
) -> Result<Vec<u8>, Refusal> {
    loop {
        let unread = Cell::new(None);
        let pickled = pickle((u, &*tpd, &*names), root, holes, (Some(source), None), &unread);
        let Some(tree) = unread.take() else {
            return pickled.map(|(bytes, _)| bytes).map_err(|(_, r)| r);
        };
        let read = crate::unpickle::type_annotation(u, tpd, names, tree);
        tpd.set_library_annotation(tree, read.map_err(crate::typer::Refusal::gap));
    }
}

/// The TASTy of `root` as `pickle_trees` gives it, with types normalized as in `file` if given:
/// keeping capture sets in a capture-checked file.
fn pickle<'a>(
    (u, tpd, names): (&'a mut Universe, &'a Tpd, &'a Names),
    root: TNodeId,
    holes: &[QuoteHole],
    (source, file): (Option<&QuoteSource>, Option<&'a File<'a>>),
    unread: &Cell<Option<tasty::AnnotationTree>>,
) -> Result<(Vec<u8>, Accessors), (Span, Refusal)> {
    let outer = u.modes.keeps_captures;
    if let Some(file) = file {
        u.modes.keeps_captures = file.facts.attributes.features.capture_checking();
    }
    let pickled = pickle_trees((&mut *u, tpd, names), root, holes, (source, file), unread);
    u.modes.keeps_captures = outer;
    pickled
}

/// The TASTy of `root`: its trees, positions if `source` is given, and the comments and
/// attributes of a file if `file` is; and the super accessors pickled, each its class and name.
/// A refusal carries the span of the innermost tree refused that has one, else `root`'s; one for
/// a library annotation tree not read yet sets `unread` to it.
fn pickle_trees<'a>(
    (u, tpd, names): (&'a mut Universe, &'a Tpd, &'a Names),
    root: TNodeId,
    holes: &[QuoteHole],
    (source, file): (Option<&QuoteSource>, Option<&'a File<'a>>),
    unread: &Cell<Option<tasty::AnnotationTree>>,
) -> Result<(Vec<u8>, Accessors), (Span, Refusal)> {
    let mut pickler = Pickler::default();
    let section = pickler.new_section("ASTs");
    let holes = holes.iter().map(|h| (h.node, (h.index, h.args.clone()))).collect();
    let mut p = TreePickler {
        u,
        tpd,
        names,
        pickler,
        buf: TreeBuffer::default(),
        types: FxHashMap::default(),
        keys: FxHashMap::default(),
        keying: false,
        binders: FxHashMap::default(),
        params: FxHashMap::default(),
        holes,
        defs: FxHashMap::default(),
        forward: FxHashMap::default(),
        shared: FxHashMap::default(),
        anew: FxHashMap::default(),
        anew_at: FxHashMap::default(),
        self_refs: FxHashSet::default(),
        param_tpts: FxHashMap::default(),
        kept_captures: FxHashMap::default(),
        capture_classes: FxHashMap::default(),
        capture_defs: FxHashMap::default(),
        accessor_class: None,
        accessor_owners: FxHashMap::default(),
        accessor_seen: None,
        annotation_seen: None,
        parents_of: None,
        compact_annotations: file
            .map_or(source.is_none_or(|s| s.compact_annotations), |f| f.facts.attributes.compact_annotations),
        file,
        call_traces: FxHashSet::default(),
        doc_comments: Vec::new(),
        method_binders: FxHashMap::default(),
        open: Vec::new(),
        super_calls: FxHashMap::default(),
        accessor_names: FxHashMap::default(),
        accessor_targets: FxHashMap::default(),
        accessor_spans: FxHashMap::default(),
        accessor_tpts: FxHashMap::default(),
        synthetic: Vec::new(),
        accessors: Vec::new(),
        type_tree: None,
        annots: Vec::new(),
        typed_tpts: Vec::new(),
        tpt_uses: FxHashMap::default(),
        member_tpts: Vec::new(),
        open_defs: Vec::new(),
        curried_closures: FxHashSet::default(),
        def_span: Span::NONE,
        tpt_spans: FxHashMap::default(),
        declared: Default::default(),
        scrutinee: None,
        pattern_selector: None,
        type_annots: Vec::new(),
        selector_annots: Vec::new(),
        root,
        origins: None,
        keyed_by_place: false,
        keyed_by_tpt: false,
        tpt_keyed: Vec::new(),
        tasty_this: false,
        refused_at: None,
        unread: None,
        repeated_params: Default::default(),
    };
    let at = |p: &TreePickler| p.refused_at.unwrap_or_else(|| p.tpd.span(root));
    let pickled = p.tree(root);
    if let Some(tree) = p.unread {
        unread.set(Some(tree));
        return Err((at(&p), library_annotations::UNREAD_ANNOTATION));
    }
    if let Err(refusal) = pickled {
        return Err((at(&p), refusal));
    }
    if !p.forward.is_empty() {
        return Err((at(&p), "a reference to a local definition outside the pickled trees".into()));
    }
    p.buf.compactify();
    let bytes = std::mem::take(&mut p.buf.buf.bytes);
    p.pickler.set_section(section, bytes);
    if let Some(source) = source {
        p.positions(root, source).map_err(|r| (at(&p), r))?;
    }
    if let (Some(file), Some(source)) = (file, source) {
        p.file_sections(&file.facts.attributes, source).map_err(|r| (at(&p), r))?;
    }
    Ok((p.pickler.assemble(), p.accessors))
}

impl TreePickler<'_> {
    /// A node of tag `tag` with a length, its content written by `f`.
    fn with_length(
        &mut self,
        tag: u8,
        f: &mut dyn FnMut(&mut Self) -> Result<(), Refusal>,
    ) -> Result<(), Refusal> {
        self.byte(tag);
        let len = self.buf.reserve_ref(true);
        f(self)?;
        let end = self.buf.buf.current_addr();
        self.buf.fill_ref(len, end, true);
        Ok(())
    }

    fn byte(&mut self, b: u8) {
        self.buf.buf.write_byte(b);
    }

    fn nat(&mut self, n: u64) {
        self.buf.buf.write_nat(n);
    }
}
