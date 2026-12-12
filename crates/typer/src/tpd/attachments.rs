//! The marks and values phases attach to trees, and the copy of a tree that keeps the sticky ones
//! (dotty's attachments and `withAttachmentsFrom`).

use super::{TNodeId, Tpd, Tree};
use rustc_hash::FxHashMap;
use syntax::ast::Span;
use tasty::{SymbolId, TypeId};

/// A mark on a tree (dotty's attachment of a `Unit` value).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    /// The `map` call a `for` ends in, returning its generator's pattern or `()` (dotty's
    /// `TrailingForMap`).
    TrailingMap,
    /// The call of a `for`'s generator followed by several value definitions, whose receiver's
    /// `map` alternatives differ in result type (dotty's `TuplingMigrationForMap`).
    TuplingMap,
    /// A pattern identifier written in back-quotes, or made of a path, a stable identifier
    /// (dotty's `Backquoted`).
    Backquoted,
    /// The `()` of a value discarded to `Unit` (dotty's `SyntheticUnit`).
    SyntheticUnit,
    /// A macro's result made in the call's source (by reflection, or an argument of the call),
    /// spanned as the splice in the macro's source: dotty's tree of the call's source at the
    /// splice's offsets.
    SplicedInCall,
    /// A tree `FirstTransform` made of a named argument (dotty's `WasNamedArg`).
    WasNamedArg,
    /// A block `DropInlined` made of an `Inlined` tree with bindings.
    InlinedBlock,
    /// A type tree whose type is pickled anew: in dotty's, a type no other tree shares.
    FreshType,
    /// An annotation tree the compiler adds, which no source writes.
    InternalAnnotation,
}

impl Mark {
    /// Lists every mark.
    pub const ALL: [Mark; 9] = [
        Mark::TrailingMap,
        Mark::TuplingMap,
        Mark::Backquoted,
        Mark::SyntheticUnit,
        Mark::SplicedInCall,
        Mark::WasNamedArg,
        Mark::InlinedBlock,
        Mark::FreshType,
        Mark::InternalAnnotation,
    ];

    /// Tells whether a copy of a tree keeps the mark (dotty's `StickyKey`).
    pub fn is_sticky(self) -> bool {
        use Mark::*;
        match self {
            TrailingMap | TuplingMap | Backquoted | SyntheticUnit | SplicedInCall | WasNamedArg
            | InlinedBlock => true,
            FreshType | InternalAnnotation => false,
        }
    }

    fn bit(self) -> u16 {
        1 << self as u16
    }
}

/// The marks and values attached to trees.
#[derive(Default)]
pub struct Attachments {
    marks: FxHashMap<TNodeId, u16>,
    /// The type with its packages as references through the path before them, as dotty's
    /// quotes see it, of each reference to an inline argument written as such a path.
    path_types: FxHashMap<TNodeId, TypeId>,
    /// The span of the outermost `Inlined` tree without bindings each tree was the expansion of.
    inlined_spans: FxHashMap<TNodeId, Span>,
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

    /// Gives each span recorded by `set_inlined_span` through `f`.
    pub fn map_inlined_spans(&mut self, f: impl Fn(Span) -> Span) {
        for span in self.attachments.inlined_spans.values_mut() {
            *span = f(*span);
        }
    }

    /// Adds a copy of tree `t` as `tree` of type `tpe` and symbol `sym`, at `t`'s span, with `t`'s
    /// sticky attachments: its sticky marks, its inlined span, and its path type if the copy has
    /// `t`'s type (dotty's `TreeCopier` and `withAttachmentsFrom`). The children are `tree`'s.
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
        let same_type = self.get(from).tpe == self.get(to).tpe;
        let a = &mut self.attachments;
        let sticky = a.marks.get(&from).map_or(0, |&bits| bits & sticky_bits());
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

/// The bits of the sticky marks.
fn sticky_bits() -> u16 {
    Mark::ALL.iter().filter(|m| m.is_sticky()).fold(0, |bits, m| bits | m.bit())
}
