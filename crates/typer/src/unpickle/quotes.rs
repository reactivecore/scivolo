// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/quoted/PickledQuotes.scala
//! Pickled quotes (dotty's `PickledQuotes.unpickleTerm`, `unpickleTypeTree`, `spliceTypes`): the
//! TASTy of a quote read into typed trees owned by the splice, each spliced type definition a
//! symbol aliasing the type it stands for, each term hole a placeholder to fill.

use super::quote_patterns::QuotePattern;
use super::{Refusal, Unpickler};
use crate::tpd::{TNodeId, Tpd, Tree as T};
use syntax::ast::{Span, TName};
use syntax::names::Names;
use tasty::{FileId, Flags, Kind, NodeId, Symbol, SymbolId, Type, TypeId, Universe, View, view};

/// A term hole of a quote: its placeholder tree, the index its pickle gives it and its arguments.
pub struct QuoteHole {
    pub node: TNodeId,
    pub index: u32,
    pub args: Vec<TNodeId>,
}

/// An unpickled quote: its TASTy file, its tree, the spliced type definitions with the types they stand for,
/// its term holes and the annotation trees of its definitions, whose holes are among its own.
pub struct Quote {
    pub file: FileId,
    pub root: TNodeId,
    pub spliced: Vec<(SymbolId, TypeId)>,
    pub holes: Vec<QuoteHole>,
    pub annotations: Vec<(SymbolId, Vec<TNodeId>)>,
}

/// An unpickled quote or quote pattern.
pub enum Unpickled {
    Quote(Quote),
    Pattern(QuotePattern),
}

/// The quote or quote pattern whose TASTy is `bytes`, owned by `owner`, its type holes filled
/// with `types`.
pub fn quote(
    (u, tpd, names): (&mut Universe, &mut Tpd, &mut Names),
    bytes: Vec<u8>,
    owner: SymbolId,
    types: &[TypeId],
) -> Result<Unpickled, Refusal> {
    let first = tpd.len();
    let (mut p, root) = unpickler(u, tpd, names, (bytes, owner))?;
    let (expr, call) = match view(p.ast(), root) {
        View::Inlined { expr, call, bindings: [] } => (expr, call),
        _ => return Err("a quote of another shape"),
    };
    let (body, spliced) = p.spliced_types(expr, types)?;
    if let Some(pattern) = p.pattern(body, &spliced)? {
        return Ok(Unpickled::Pattern(pattern));
    }
    let call = call.map(|c| p.tpt(c)).transpose()?;
    let expansion = p.term(body)?;
    p.read_quote_annotations();
    let tpe = p.tpd.tpe(expansion);
    let bindings = p.tpd.list(&[]);
    let root_tree = p.bare(T::Inlined { call, bindings, expansion }, Some(tpe), None);
    let root = p.positioned(root, root_tree);
    p.tpd.note_quote_source(first, p.file);
    let annotations = std::mem::take(&mut p.quoted.read);
    let holes = p.holes.take().unwrap_or_default();
    let holes = super::quoted_annotations::holes_in_order(p.tpd, root, &annotations, holes);
    Ok(Unpickled::Quote(Quote { file: p.file, root, spliced, holes, annotations }))
}

/// The type whose TASTy is `bytes`, its type holes filled with `types`; `Err` for a type pattern.
pub fn quoted_type(
    (u, tpd, names): (&mut Universe, &mut Tpd, &mut Names),
    bytes: Vec<u8>,
    owner: SymbolId,
    types: &[TypeId],
) -> Result<Result<QuotedType, QuotePattern>, Refusal> {
    let (mut p, root) = unpickler(u, tpd, names, (bytes, owner))?;
    let (body, spliced) = p.spliced_types(root, types)?;
    if let Some(pattern) = p.type_pattern(body, &spliced)? {
        return Ok(Err(pattern));
    }
    let tpt = p.tpt(body)?;
    let (tpe, span) = (p.tpd.tpe(tpt), p.tpd.span(tpt));
    p.check(tpe)?;
    let tpe = p.u.map_type(tpe, &mut |u, part| match u.sym_ref(part) {
        Some((None, s)) => spliced.iter().find(|&&(x, _)| x == s).map(|&(_, t)| t),
        _ => None,
    });
    Ok(Ok(QuotedType { tpe, span }))
}

/// A type quote: its type and the span of its type tree.
pub struct QuotedType {
    pub tpe: TypeId,
    pub span: Span,
}

/// Makes the unpickler of the quote whose TASTy is `bytes`, owned by `owner`, and finds its root.
pub fn unpickler<'a>(
    u: &'a mut Universe,
    tpd: &'a mut Tpd,
    names: &'a mut Names,
    (bytes, owner): (Vec<u8>, SymbolId),
) -> Result<(Unpickler<'a>, NodeId), Refusal> {
    let file = u.load_quote(bytes).map_err(|_| "a quote of unreadable TASTy")?;
    let root = *u.file(file).0.roots().first().ok_or("an empty quote")?;
    super::define_specials(u)?;
    let holes = Some(Vec::new());
    let p = Unpickler { holes, ..Unpickler::new((u, tpd, names), file, owner) };
    Ok((p, root))
}

impl Unpickler<'_> {
    /// The tree at `id` without the type definitions a quote with type holes starts with, and
    /// those definitions' symbols, each an alias of its type in `types` (dotty's `spliceTypes`):
    /// the one with the index of its hole, in a quote of Scala 3.0 or 3.1 the one at its place.
    fn spliced_types(
        &mut self,
        id: NodeId,
        types: &[TypeId],
    ) -> Result<(NodeId, Vec<(SymbolId, TypeId)>), Refusal> {
        let k = self.kids(id);
        let holes = self.spliced_type_holes(id);
        if holes.is_empty() {
            return Ok((id, Vec::new()));
        }
        let mut spliced = Vec::new();
        for (i, (&def, hole)) in k[1..].iter().zip(holes).enumerate() {
            let index = if hole.of_bounds { i } else { self.ast().node(hole.node).a as usize };
            let hole = hole.node;
            let tpe = *types.get(index).ok_or("a quote type hole without its type")?;
            let pickled = self.ty(self.kids(hole)[0]);
            let alias = self.u.intern_type(Type::Alias(tpe));
            let sym = self.spliced_type_symbol(def, alias);
            spliced.push((sym, tpe));
            self.record_pickled_hole(sym, def, pickled);
        }
        Ok((k[0], spliced))
    }

    /// Defines the symbol of spliced type definition `def` with info `info`, not entered in its
    /// owner.
    pub fn spliced_type_symbol(&mut self, def: NodeId, info: TypeId) -> SymbolId {
        let sym = self.u.define(Symbol {
            name: self.name(def),
            kind: Kind::Type,
            owner: Some(self.owner),
            flags: Flags::default().with(tasty::tags::SYNTHETIC),
            target: None,
            is_extern: false,
            name_kind: self.name_kind(def),
            decls: Vec::new(),
            tree: Some((self.file, def)),
        });
        self.u.unenter(sym);
        self.u.set_info(sym, info);
        sym
    }

    /// `HOLE`: a placeholder of the hole's type, recorded with its index and arguments.
    pub fn hole(&mut self, id: NodeId) -> Result<TNodeId, Refusal> {
        let k = self.kids(id);
        let index = self.ast().node(id).a as u32;
        let tpe = self.ty(k[0]);
        let args = k[1..].iter().map(|&a| self.term(a)).collect::<Result<_, _>>()?;
        let name = TName { name: self.names.intern("<hole>"), is_type: false };
        let node = self.bare(T::Ident { name }, Some(tpe), None);
        self.holes.as_mut().ok_or("a hole outside a quote")?.push(QuoteHole { node, index, args });
        Ok(node)
    }
}
