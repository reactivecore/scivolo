//! The marks and values phases attach to trees, and the copy of a tree that keeps the sticky ones
//! (dotty's attachments and `withAttachmentsFrom`).

use super::{Mark, TNodeId, Tpd, Tree};
use rustc_hash::FxHashMap;
use syntax::ast::{Span, TName};
use tasty::{SymbolId, TypeId};

/// The marks and values attached to trees.
#[derive(Default)]
pub struct Attachments {
    marks: FxHashMap<TNodeId, u32>,
    /// The type with its packages as references through the path before them, as dotty's
    /// quotes see it, of each reference to an inline argument written as such a path.
    path_types: FxHashMap<TNodeId, TypeId>,
    /// The span of the outermost `Inlined` tree without bindings each tree was the expansion of.
    inlined_spans: FxHashMap<TNodeId, Span>,
    /// The tree each tree was made of in its place: the expression a literal was folded from
    /// (dotty's `Typer.AdaptedTree`), the written type of a pattern tested by a `TypeTest`, the
    /// definition of a quote pattern's type variable.
    adapted: FxHashMap<TNodeId, TNodeId>,
    /// The typed type classes of the `derives` clause whose instances each class holds (dotty's
    /// `Deriving.OriginalTypeClass`).
    type_classes: FxHashMap<SymbolId, Vec<TNodeId>>,
    /// The `CanEqual` instance found for each comparison or pattern compared by equality.
    evidence: FxHashMap<TNodeId, TNodeId>,
    /// The name written for each reference to an imported member renamed by its import (dotty's
    /// `CheckUnused.OriginalName`).
    original_names: FxHashMap<TNodeId, TName>,
}

impl Tpd {
    /// Marks `id` with `mark`.
    pub fn mark(&mut self, id: TNodeId, mark: Mark) {
        *self.attachments.marks.entry(id).or_default() |= mark.bit();
    }

    /// Removes `mark` from `id`.
    pub fn unmark(&mut self, id: TNodeId, mark: Mark) {
        if let Some(bits) = self.attachments.marks.get_mut(&id) {
            *bits &= !mark.bit();
        }
    }

    pub fn has_mark(&self, id: TNodeId, mark: Mark) -> bool {
        self.attachments.marks.get(&id).is_some_and(|bits| bits & mark.bit() != 0)
    }

    /// Records `path`, the type of `t` with the packages of its path as references through it.
    pub fn set_path_type(&mut self, t: TNodeId, path: TypeId) {
        self.attachments.path_types.insert(t, path);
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
            _ => self.attachments.path_types.get(&t).copied(),
        }
    }

    /// Records `span`, that of the outermost `Inlined` tree without bindings `t` is the expansion
    /// of.
    pub fn set_inlined_span(&mut self, t: TNodeId, span: Span) {
        self.attachments.inlined_spans.insert(t, span);
    }

    /// The span of the outermost `Inlined` tree without bindings `t` is the expansion of, if any.
    pub fn inlined_span(&self, t: TNodeId) -> Option<Span> {
        self.attachments.inlined_spans.get(&t).copied()
    }

    /// Records `from`, the tree `t` was made of in its place.
    pub fn set_adapted(&mut self, t: TNodeId, from: TNodeId) {
        self.attachments.adapted.insert(t, from);
    }

    /// The tree `t` was made of in its place, if any.
    pub fn adapted(&self, t: TNodeId) -> Option<TNodeId> {
        self.attachments.adapted.get(&t).copied()
    }

    /// Records `tc`, the typed type class of a `derives` clause whose instance class `holder` holds.
    pub fn add_derived_type_class(&mut self, holder: SymbolId, tc: TNodeId) {
        self.attachments.type_classes.entry(holder).or_default().push(tc);
    }

    /// The typed type classes of the `derives` clause whose instances class `holder` holds.
    pub fn derived_type_classes(&self, holder: SymbolId) -> &[TNodeId] {
        self.attachments.type_classes.get(&holder).map_or(&[], Vec::as_slice)
    }

    /// Records `evidence`, the `CanEqual` instance found for comparison or pattern `host`.
    pub fn set_evidence(&mut self, host: TNodeId, evidence: TNodeId) {
        self.attachments.evidence.insert(host, evidence);
    }

    /// The `CanEqual` instance found for comparison or pattern `host`, if any.
    pub fn evidence(&self, host: TNodeId) -> Option<TNodeId> {
        self.attachments.evidence.get(&host).copied()
    }

    /// Records `name`, the name written for reference `t` to a member of another name.
    pub fn set_original_name(&mut self, t: TNodeId, name: TName) {
        self.attachments.original_names.insert(t, name);
    }

    /// The name written for reference `t`, if its member has another name.
    pub fn original_name(&self, t: TNodeId) -> Option<TName> {
        self.attachments.original_names.get(&t).copied()
    }

    /// Gives each span recorded by `set_inlined_span` through `f`.
    pub fn map_inlined_spans(&mut self, f: impl Fn(Span) -> Span) {
        for span in self.attachments.inlined_spans.values_mut() {
            *span = f(*span);
        }
    }

    /// Adds a copy of tree `t` as `tree` of type `tpe` and symbol `sym`, at `t`'s span, with `t`'s
    /// sticky attachments: its sticky marks, its inlined span, the source of its quote, and its
    /// path type if the copy has `t`'s type (dotty's `TreeCopier` and `withAttachmentsFrom`). The
    /// children are `tree`'s.
    pub fn copy_node(
        &mut self,
        t: TNodeId,
        tree: Tree,
        tpe: Option<TypeId>,
        sym: Option<SymbolId>,
    ) -> TNodeId {
        let copy = self.node(tree, self.span(t), tpe, sym);
        self.add_sticky_attachments(t, copy);
        copy
    }

    /// Gives tree `to` the sticky attachments of tree `from` as `copy_node` gives them to a copy,
    /// beside its own: for `to` made `from` in place.
    pub fn add_sticky_attachments(&mut self, from: TNodeId, to: TNodeId) {
        self.copy_quote_source(from, to);
        let same_type = self.get(from).tpe == self.get(to).tpe;
        let a = &mut self.attachments;
        let sticky = a.marks.get(&from).map_or(0, |&bits| bits & Mark::sticky_bits());
        if sticky != 0 {
            *a.marks.entry(to).or_default() |= sticky;
        }
        if let Some(&span) = a.inlined_spans.get(&from) {
            a.inlined_spans.insert(to, span);
        }
        if let Some(&path) = a.path_types.get(&from).filter(|_| same_type) {
            a.path_types.insert(to, path);
        }
    }
}
