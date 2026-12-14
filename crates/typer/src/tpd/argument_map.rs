// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/ast/TreeTypeMap.scala
//   compiler/src/dotty/tools/dotc/core/tasty/TreePickler.scala
//! Copies of annotation trees with their references mapped.

use super::{Build, TNodeId, Tpd, Tree, TreeTypeMap, map_children};
use crate::typer::Refusal;
use syntax::ast::Span;
use syntax::ast::constant::Constant;
use syntax::names::Names;
use tasty::{SymbolId, TypeId, Universe};

/// The references of an annotation tree mapped: each type in the tree with the type replacing it.
pub struct ArgumentMap {
    pairs: Vec<(TypeId, TypeId)>,
    /// The copies of the definitions in the tree.
    defined: TreeTypeMap,
}

impl ArgumentMap {
    /// Copies annotation tree `tree`, which defines `symbols`, owners first, with each type of
    /// `pairs` replaced by the other.
    pub fn mapped(
        tpd: &mut Tpd,
        u: &mut Universe,
        names: &mut Names,
        (tree, symbols): (TNodeId, &[SymbolId]),
        pairs: Vec<(TypeId, TypeId)>,
    ) -> Result<TNodeId, Refusal> {
        let mut map = ArgumentMap { pairs, defined: TreeTypeMap::default() };
        let copies: Vec<_> = symbols.iter().map(|&s| (s, map.defined.declared_fresh(u, s))).collect();
        for (s, copy) in copies {
            let info = u.info(s);
            let info = map.map(u, info);
            u.set_info(copy, info);
        }
        map.copy((tpd, u, names), tree)
    }

    /// Copies `t` with its types mapped, an explicit `C.this` mapped to another path as
    /// `null.asInstanceOf[path]` (dotty's `pickleCapturedThis`).
    fn copy(
        &self,
        (tpd, u, names): (&mut Tpd, &mut Universe, &mut Names),
        t: TNodeId,
    ) -> Result<TNodeId, Refusal> {
        let node = tpd.get(t);
        let (mut tree, span, tpe, sym) = (node.tree.clone(), node.span, node.tpe, node.sym);
        let sym = sym.map(|s| self.defined.syms.get(&s).copied().unwrap_or(s));
        let tpe = tpe.map(|tpe| self.map(u, tpe));
        if let (Tree::This { qual }, Some(tpe)) = (&tree, tpe)
            && matches!(tpd.tree(*qual), Tree::Ident { name } if !names.text(name.name).is_empty())
            && u.this_of(tpe).is_none()
        {
            return captured_this((tpd, u, names), tpe, span);
        }

        if let Tree::ClassLiteral { tpe } = &mut tree {
            *tpe = self.map(u, *tpe);
        }
        let children: Vec<_> = tpd.children(t).iter().copied().collect();
        let copy = tpd.node(tree, span, tpe, sym);
        let mut copies = Vec::with_capacity(children.len());
        for c in children {
            copies.push(self.copy((&mut *tpd, &mut *u, &mut *names), c)?);
        }
        let mut copies = copies.into_iter();
        map_children(tpd, copy, &mut |_, c| copies.next().unwrap_or(c));

        if let Tree::This { qual } = *tpd.tree(copy)
            && tpd.get(copy).tpe != tpd.get(t).tpe
        {
            tpd.mark_unpositioned_qual(qual);
        }
        tpd.mark_if_unchanged(t, copy);
        Ok(copy)
    }

    fn map(&self, u: &mut Universe, t: TypeId) -> TypeId {
        u.map_type(t, &mut |u, part| {
            let mapped = self.pairs.iter().find(|p| p.0 == part).map(|p| p.1);
            mapped.or_else(|| self.defined.renamed_ref(u, part))
        })
    }
}

/// Makes `null.asInstanceOf[tpe]`, the cast alone at `span` if that is not empty.
fn captured_this(
    (tpd, u, names): (&mut Tpd, &mut Universe, &mut Names),
    tpe: TypeId,
    span: Span,
) -> Result<TNodeId, Refusal> {
    let unit = u.defn().unit;
    let mut build = Build::new(tpd, u, names, unit);
    let null = build.literal(Constant::Null, Span::NONE);
    let cast = build.cast_to(null, tpe, Span::NONE)?;
    if span.exists() && span.start() != span.end() {
        tpd.get_mut(cast).span = span;
    }
    Ok(cast)
}
