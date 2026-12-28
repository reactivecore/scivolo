//! Untyped trees, as dotty's parser produces them, and the `Ast` that holds the trees of one
//! source file.

pub mod children;
pub mod constant;
mod copy;
mod deep_copy;
mod doc_comments;
mod dollar_idents;
pub mod flags;
pub mod from_digits;
mod kinds;
pub mod modifiers;
mod path;
mod positions;
pub mod print;
mod retaining;
pub mod span;
pub mod tree;

pub use span::Span;
pub use tree::{List, NodeId, TName, Tree};

use modifiers::Modifiers;
use tree::{Clauses, ModsId};

/// Facts dotty keeps as tree attachments.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Attrs(u32);

impl Attrs {
    pub const BACKQUOTED: Attrs = Attrs(1);
    pub const HAS_END_MARKER: Attrs = Attrs(1 << 1);
    /// An `Apply` of a `using` argument clause.
    pub const USING_APPLY: Attrs = Attrs(1 << 2);
    /// A `()` literal the parser or desugaring inserted.
    pub const SYNTHETIC_UNIT: Attrs = Attrs(1 << 3);
    /// A capture variable `C^`, on its definition and its bounds.
    pub const CAPTURE_VAR: Attrs = Attrs(1 << 4);
    /// A `@retains` annotation made from a capture set.
    pub const RETAINS_ANNOT: Attrs = Attrs(1 << 5);
    /// A `Block` an XML literal made (dotty's `XMLBlock`).
    pub const XML_BLOCK: Attrs = Attrs(1 << 6);
    /// An `Apply` of an infix operator to a tuple, `a op (b, c)`.
    pub const INFIX_TUPLE_APPLY: Attrs = Attrs(1 << 7);
    /// A tuple of pattern variables that desugaring made.
    pub const FOR_ARTIFACT: Attrs = Attrs(1 << 8);
    /// A definition of a pattern variable.
    pub const PATTERN_VAR: Attrs = Attrs(1 << 9);
    /// The `map` of a `for` whose body is its pattern.
    pub const TRAILING_FOR_MAP: Attrs = Attrs(1 << 10);
    /// A `map` of a `for` over several aliases.
    pub const TUPLING_FOR_MAP: Attrs = Attrs(1 << 11);
    /// An operator selection whose operator starts a new line.
    pub const MULTI_LINE_INFIX: Attrs = Attrs(1 << 12);
    /// An `Apply` made of an infix operation.
    pub const WAS_TYPED_INFIX: Attrs = Attrs(1 << 13);
    /// A selector checked to match the pattern of a pattern definition.
    pub const CHECK_PAT_DEF: Attrs = Attrs(1 << 14);
    /// A selector checked to match the pattern of a generator.
    pub const CHECK_GEN_FROM: Attrs = Attrs(1 << 15);
    /// An evidence parameter made of a context bound.
    pub const EVIDENCE: Attrs = Attrs(1 << 16);
    /// A companion object that receives the `derives` clause of its class.
    pub const DERIVING_COMPANION: Attrs = Attrs(1 << 17);
    /// The last case of an enum, whose expansion adds the enum's lookup methods.
    pub const ENUM_LOOKUPS: Attrs = Attrs(1 << 18);
    /// A template of an enum value, which gets a singleton mirror.
    pub const SINGLETON_MIRROR: Attrs = Attrs(1 << 19);
    /// A selection `e._` desugared from `e _` (dotty's `PostfixOp(e, Ident(_))`).
    pub const ETA_UNDERSCORE: Attrs = Attrs(1 << 20);
    /// An application whose arguments are in parentheses.
    pub const PAREN_ARGS: Attrs = Attrs(1 << 21);
    /// A companion object that receives the `derives` clause of its class, kept through copies.
    pub const DERIVES_OF_CLASS: Attrs = Attrs(1 << 22);
    /// An applied type or an extractor pattern made of an infix operation.
    pub const INFIX_OP: Attrs = Attrs(1 << 23);
    /// An infix operation whose right operand is a block or a match, not in parentheses.
    pub const INFIX_BLOCK_RIGHT: Attrs = Attrs(1 << 24);
    /// A tree desugaring puts in several places that keeps its typed tree when typed again (the
    /// `this.e` of an enum's `$values` and `valueOf`, the enum class reference of `rawRef`, the
    /// `ordinal` of `fromOrdinal`, the type of an extension's parameter and its parts).
    pub const TYPED_IN_PLACE: Attrs = Attrs(1 << 25);
    /// The message prefix of the error of an enum's `valueOf` or `fromOrdinal`, which the typer
    /// writes with the enum class's full name.
    pub const ENUM_LOOKUP_MESSAGE: Attrs = Attrs(1 << 26);
    /// The selector of the match of a partial function's cases, which dotty's `ExpandSAMs` makes
    /// exhaustive with a default case.
    pub const PARTIAL_CASES: Attrs = Attrs(1 << 27);

    pub fn contains(self, a: Attrs) -> bool {
        self.0 & a.0 == a.0
    }

    pub fn union(self, a: Attrs) -> Attrs {
        Attrs(self.0 | a.0)
    }
}

pub struct Node {
    pub tree: Tree,
    pub span: Span,
    pub attrs: Attrs,
}

/// The trees of one source file with their spans, the lists of trees they hold, and their
/// modifiers, addressed by `NodeId`, `List`, `Clauses` and `ModsId`.
#[derive(Default)]
pub struct Ast {
    nodes: Vec<Node>,
    lists: Vec<NodeId>,
    clauses: Vec<List>,
    mods: Vec<Modifiers>,
    parens: rustc_hash::FxHashMap<NodeId, Span>,
    dollar_idents: rustc_hash::FxHashMap<crate::source::Offset, crate::names::Name>,
    doc_comments: rustc_hash::FxHashMap<NodeId, Span>,
    /// The offsets the lines of the parsed sources start at, in increasing order.
    line_starts: Vec<crate::source::Offset>,
}

/// How much of an `Ast` there is, for `shift_spans`.
pub struct Mark {
    nodes: usize,
    mods: usize,
    lines: usize,
}

impl Ast {
    /// An `Ast` with room for the trees of `source_len` bytes of source, up to 1 MiB: one tree
    /// per 5 bytes, as in dotty's test suites.
    pub fn for_source(source_len: usize) -> Ast {
        let source_len = source_len.min(1 << 20);
        Ast {
            nodes: Vec::with_capacity(source_len / 5),
            lists: Vec::with_capacity(source_len / 12),
            clauses: Vec::with_capacity(source_len / 128),
            mods: Vec::with_capacity(source_len / 20),
            ..Ast::default()
        }
    }

    /// A new node, spanning the envelope of its children as in dotty.
    pub fn node(&mut self, tree: Tree) -> NodeId {
        self.nodes.push(Node { tree, span: Span::NONE, attrs: Attrs::default() });
        let id = NodeId::new(self.nodes.len() - 1);
        let span = self.envelope(id, Span::NONE);
        self.get_mut(id).span = span;
        id
    }

    /// Lists the ids of all trees, also of those another replaced.
    pub fn ids(&self) -> impl Iterator<Item = NodeId> + use<> {
        (0..self.nodes.len()).map(NodeId::new)
    }

    pub fn get(&self, id: NodeId) -> &Node {
        &self.nodes[id.index()]
    }

    pub fn get_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id.index()]
    }

    pub fn tree(&self, id: NodeId) -> &Tree {
        &self.get(id).tree
    }

    /// The span of `id`; a `Thicket`'s is the union of its trees' spans.
    pub fn span(&self, id: NodeId) -> Span {
        match self.tree(id) {
            Tree::Thicket { trees } => {
                self.items(*trees).iter().fold(Span::NONE, |s, &t| s.union(self.span(t)))
            }
            _ => self.get(id).span,
        }
    }

    pub fn add_attrs(&mut self, id: NodeId, a: Attrs) {
        self.get_mut(id).attrs.0 |= a.0;
    }

    pub fn remove_attrs(&mut self, id: NodeId, a: Attrs) {
        self.get_mut(id).attrs.0 &= !a.0;
    }

    pub fn attrs(&self, id: NodeId) -> Attrs {
        self.get(id).attrs
    }

    /// Finds the trees that carry all of `a`.
    pub fn with_attrs(&self, a: Attrs) -> impl Iterator<Item = NodeId> + '_ {
        let ids = self.nodes.iter().enumerate().filter(move |(_, n)| n.attrs.contains(a));
        ids.map(|(i, _)| NodeId::new(i))
    }

    pub fn list(&mut self, items: &[NodeId]) -> List {
        let start = self.lists.len();
        self.lists.extend_from_slice(items);
        List::new(start, items.len())
    }

    pub fn items(&self, l: List) -> &[NodeId] {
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

    pub fn mods(&mut self, m: Modifiers) -> ModsId {
        self.mods.push(m);
        ModsId::new(self.mods.len() - 1)
    }

    pub fn modifiers(&self, id: ModsId) -> &Modifiers {
        &self.mods[id.index()]
    }

    pub fn modifiers_mut(&mut self, id: ModsId) -> &mut Modifiers {
        &mut self.mods[id.index()]
    }

    /// Records the lines of parsed source `source`.
    pub fn add_lines(&mut self, source: &crate::source::SourceFile) {
        self.line_starts.extend_from_slice(source.line_starts());
    }

    /// Determines the 1-based line of `offset` in its source, the one starting at `source_start`;
    /// none if no lines of it are recorded.
    pub fn line(&self, offset: crate::source::Offset, source_start: crate::source::Offset) -> Option<usize> {
        let before = self.line_starts.partition_point(|&l| l < source_start);
        let line = self.line_starts.partition_point(|&l| l <= offset) - before;
        (line > 0).then_some(line)
    }

    /// Counts the trees, modifiers and line starts there are, for `shift_spans`.
    pub fn mark(&self) -> Mark {
        Mark { nodes: self.nodes.len(), mods: self.mods.len(), lines: self.line_starts.len() }
    }

    /// Moves the spans of the trees, their dropped parentheses and modifiers and the line starts
    /// added since `mark` `by` bytes later.
    pub fn shift_spans(&mut self, mark: Mark, by: crate::source::Offset) {
        let Mark { nodes, mods, lines } = mark;
        self.line_starts[lines..].iter_mut().for_each(|l| *l += by);
        self.nodes[nodes..].iter_mut().for_each(|n| n.span = n.span.shifted(by));
        let written = self.mods[mods..].iter_mut().flat_map(|m| m.mods.iter_mut());
        written.for_each(|m| m.span = m.span.shifted(by));
        let docs = self.doc_comments.iter_mut().filter(|(id, _)| id.index() >= nodes);
        docs.for_each(|(_, span)| *span = span.shifted(by));
        let parens = self.parens.iter_mut().filter(|(id, _)| id.index() >= nodes);
        parens.for_each(|(_, span)| *span = span.shifted(by));
    }
}
