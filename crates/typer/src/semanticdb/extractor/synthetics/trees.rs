// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/semanticdb/SyntheticsExtractor.scala
//   compiler/src/dotty/tools/dotc/semanticdb/generated/Tree.scala

//! The SemanticDB `Tree`s of the synthetics (dotty's `SyntheticsExtractor.TreeOps`).

use super::super::Extractor;
use crate::semanticdb::occurrences::Range;
use crate::semanticdb::proto::Message;
use crate::semanticdb::types::SemanticTypes;
use crate::tpd::{TNodeId, Tree};
use syntax::ast::Span;
use tasty::{SymbolId, Type};

/// The field numbers of the cases of a `Tree` and of their fields.
mod field {
    pub const APPLY: u32 = 1;
    pub const ID: u32 = 3;
    pub const ORIGINAL: u32 = 6;
    pub const SELECT: u32 = 7;
    pub const TYPE_APPLY: u32 = 8;
    /// The function of an `ApplyTree` or `TypeApplyTree`, the qualifier of a `SelectTree`, the
    /// symbol of an `IdTree` and the range of an `OriginalTree`.
    pub const FIRST: u32 = 1;
    /// The arguments of an `ApplyTree` or `TypeApplyTree` and the `IdTree` of a `SelectTree`.
    pub const SECOND: u32 = 2;
    /// The properties of an `ApplyTree`.
    pub const PROPERTIES: u32 = 3;
}

/// A `Tree` message, `None` for dotty's `Tree.Empty`.
pub type STree = Option<Message>;

impl Extractor<'_> {
    /// Translates argument `t` of a synthetic: applications by their function as a qualifier
    /// tree, identifiers and selections by their symbol, other trees as `Tree.Empty` (dotty's
    /// `toSemanticTree`).
    pub fn semantic_tree(&mut self, t: TNodeId) -> STree {
        match *self.tpd.tree(t) {
            Tree::Apply { fun, args } => {
                let fun = self.qualifier_tree(fun);
                let args: Vec<_> = self.tpd.items(args).to_vec();
                let args = args.into_iter().map(|a| self.semantic_tree(a)).collect::<Vec<_>>();
                Some(apply_tree(Some(fun), &args, 0))
            }
            Tree::TypeApply { fun, args } => {
                let fun = self.qualifier_tree(fun);
                let args: Vec<_> = self.tpd.items(args).to_vec();
                Some(self.type_apply_tree(fun, &args))
            }
            Tree::Ident { .. } | Tree::Select { .. } => Some(self.id_tree(t)),
            _ => None,
        }
    }

    /// Translates function `t` of an application: a selection of a member not of its qualifier's
    /// symbol as a `SelectTree`, else the tree's symbol (dotty's `toSemanticQualifierTree`).
    pub fn qualifier_tree(&mut self, t: TNodeId) -> Message {
        if let Tree::Select { qualifier, .. } = *self.tpd.tree(t) {
            let owner = self.tree_symbol(t).and_then(|s| self.u.symbol(s).owner);
            if owner != self.tree_symbol(qualifier) {
                let qualifier = self.id_tree(qualifier);
                let id = self.id_message(t);
                return select_tree(&qualifier, &id);
            }
        }
        self.id_tree(t)
    }

    /// Encodes a `TypeApplyTree` of `fun` with the types of type arguments `args`, the fake
    /// symbols in each owned by the argument's symbol, or by none (the root) if it has none.
    pub fn type_apply_tree(&mut self, fun: Message, args: &[TNodeId]) -> Message {
        let mut body = Message::default();
        body.message(field::FIRST, &fun);
        for &a in args {
            let owner = self.tree_symbol(a).unwrap_or_else(|| self.u.root());
            let tpe = self.tpd.tpe(a);
            let mut types = SemanticTypes::new(self.u, &mut self.symbols, &mut self.scopes, owner);
            let translated = types.translate(tpe).ok().flatten();
            body.message(field::SECOND, &translated.unwrap_or_default());
        }
        case_of(field::TYPE_APPLY, &body)
    }

    /// Encodes the `IdTree` of `t`'s symbol as a `Tree` (dotty's `toSemanticId`).
    pub fn id_tree(&mut self, t: TNodeId) -> Message {
        case_of(field::ID, &self.id_message(t))
    }

    /// Encodes the `IdTree` message of `t`'s symbol, empty for a tree without one.
    pub fn id_message(&mut self, t: TNodeId) -> Message {
        let symbol = match self.tree_symbol(t) {
            Some(sym) => self.symbols.name(self.u, sym, None),
            None => String::new(),
        };
        let mut out = Message::default();
        out.string(field::FIRST, &symbol);
        out
    }

    /// Determines the symbol of `t`: that of the function of an application or of the expression
    /// of a typed expression, the type symbol of a type tree (dotty's `Tree.symbol`).
    pub fn tree_symbol(&self, mut t: TNodeId) -> Option<SymbolId> {
        while let Tree::Apply { fun: inner, .. }
        | Tree::TypeApply { fun: inner, .. }
        | Tree::Typed { expr: inner, .. } = *self.tpd.tree(t)
        {
            t = inner;
        }
        if self.tpd.sym(t).is_some() || !matches!(self.tpd.tree(t), Tree::TypeTree { .. }) {
            return self.tpd.sym(t);
        }
        let mut tpe = self.tpd.tpe(t);
        while let Type::Annotated(inner, _) = *self.u.ty(tpe) {
            tpe = inner;
        }
        if let Type::This(class) = *self.u.ty(tpe) {
            tpe = class;
        }
        match *self.u.ty(tpe) {
            Type::Sym(_, sym) => Some(sym),
            _ => None,
        }
    }

    /// Determines the range of `span` in the document's source.
    pub fn range_of(&self, span: Span) -> Range {
        Range::of(span, self.source, self.base)
    }

    /// Encodes the `OriginalTree` of the source at `span` (dotty's `toSemanticOriginal`).
    pub fn original_tree(&self, span: Span) -> Message {
        let mut body = Message::default();
        body.message(field::FIRST, &self.range_of(span).message());
        case_of(field::ORIGINAL, &body)
    }
}

/// Encodes an `ApplyTree` of `fun`, written unless empty, with `args` and `properties`.
pub fn apply_tree(fun: STree, args: &[STree], properties: i32) -> Message {
    let mut body = Message::default();
    body.optional(field::FIRST, fun.as_ref());
    args.iter().for_each(|a| body.message(field::SECOND, a.as_ref().unwrap_or(&Message::default())));
    body.enumeration(field::PROPERTIES, properties);
    case_of(field::APPLY, &body)
}

/// Encodes a `SelectTree` of `qualifier`, a `Tree`, and `id`, an `IdTree`.
pub fn select_tree(qualifier: &Message, id: &Message) -> Message {
    let mut body = Message::default();
    body.message(field::FIRST, qualifier);
    body.message(field::SECOND, id);
    case_of(field::SELECT, &body)
}

/// Encodes a `Tree` message of case `case` with fields `body`.
fn case_of(case: u32, body: &Message) -> Message {
    let mut out = Message::default();
    out.message(case, body);
    out
}
