// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/staging/CrossStageSafety.scala
//   compiler/src/dotty/tools/dotc/staging/HealType.scala
//   compiler/src/dotty/tools/dotc/staging/QuoteTypeTags.scala
//! The types of a quote's body healed as dotty's `CrossStageSafety` heals them before the quote
//! is pickled: aliases dealiased, a type of level 0 made `t.Underlying` of its tag `t`.

use super::avoid::avoided;
use super::{SPLICE, staged};
use crate::phases::literals::is_wildcard;
use crate::phases::walk::children;
use crate::{Lower, Result, unsupported};
use rustc_hash::FxHashSet;
use tasty::{Kind, SymbolId, Type, TypeId, Universe};
use typer::tpd::{TNodeId, Tree, tagged_type};

/// The name of the type member of `scala.quoted.Type` a tag's type is.
pub const UNDERLYING: &str = "Underlying";

/// The tags of a quote's types of level 0 and those the healed body uses.
struct Healer<'t> {
    tags: &'t [(TypeId, TypeId)],
    /// The tags used, each with the tree order of its first use and the order of the uses there.
    used: Vec<(TypeId, (usize, usize))>,
    at: (usize, usize),
    /// Each use of a tag with the tree whose type has it.
    uses: Vec<(TypeId, TNodeId)>,
    /// The tree whose type is healed, a definition's type tree for its symbol's info.
    node: TNodeId,
    /// The definitions of the body, where references of an earlier level without a tag are checked.
    defined: Option<&'t FxHashSet<SymbolId>>,
    /// The first definition of an earlier level a healed type refers to without a tag.
    missing: Option<SymbolId>,
}

/// Heals the trees of quote body `body` outside its splices, inner trees first: a type tree
/// whose type changes becomes a `TypeTree`, an applied type tree takes its parts' types, a
/// definition and a pattern variable get their symbol's info healed, a wildcard, an extractor
/// pattern and a splice their type, a splice's without the types of level 0; the other trees
/// keep theirs. Returns the tags `tags` of the types of level 0 the body uses, in the order
/// dotty records them; refuses a healed type referring to a definition of level 0 without one,
/// and reports a tag that is not a stable path where the body uses it.
pub fn heal(l: &mut Lower, body: TNodeId, tags: &[(TypeId, TypeId)]) -> Result<Vec<TypeId>> {
    let (mut order, mut todo, mut defined) = (Vec::new(), vec![body], FxHashSet::default());
    while let Some(t) = todo.pop() {
        order.push(t);
        if let Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::TypeDef { .. } | Tree::Bind { .. } =
            l.tpd.tree(t)
        {
            defined.extend(l.tpd.sym(t));
        }
        if staged(l, t, SPLICE).is_none() {
            todo.extend(children(l.tpd, t).into_iter().rev());
        }
    }
    let mut h = Healer::new(tags, body);
    h.defined = Some(&defined);
    let mut changed = FxHashSet::default();
    for (at, &t) in order.iter().enumerate().rev() {
        (h.at, h.node) = ((at, 0), t);
        if let Tree::ValDef { tpt, .. } | Tree::DefDef { tpt, .. } = *l.tpd.tree(t) {
            h.node = tpt;
        }
        if let Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::Bind { .. } = l.tpd.tree(t)
            && let Some(s) = l.tpd.sym(t)
        {
            let info = l.u.info(s);
            let healed = h.healed(l.u, info);
            l.u.set_info(s, healed);
            continue;
        }
        let Some(tpe) = l.tpd.get(t).tpe else { continue };
        let healed = match *l.tpd.tree(t) {
            _ if staged(l, t, SPLICE).is_some() => {
                let widened = l.u.widen(tpe);
                h.healed(l.u, widened);
                let healed = Healer::new(&[], t).healed(l.u, widened);
                avoided(l.u, healed)
            }
            Tree::ValDef { .. } | Tree::DefDef { .. } | Tree::Bind { .. } => continue,
            Tree::Ident { .. } if is_wildcard(l, t) => h.healed(l.u, tpe),
            Tree::Ident { name } if !name.is_type => continue,
            Tree::Ident { .. } | Tree::SingletonTypeTree { .. } => h.retyped(l, t, tpe),
            Tree::Select { name, .. } if name.is_type => h.retyped(l, t, tpe),
            Tree::AppliedTypeTree { tpt, args } => {
                let parts = std::iter::once(tpt).chain(l.tpd.items(args).iter().copied());
                if !parts.clone().any(|p| changed.contains(&p)) {
                    continue;
                }
                let parts: Vec<TypeId> = parts.map(|p| l.tpd.tpe(p)).collect();
                let applied = l.u.intern_applied(parts[0], &parts[1..]);
                l.u.beta_reduced(applied)
            }
            Tree::TypeTree { .. } | Tree::UnApply { .. } => h.healed(l.u, tpe),
            _ => continue,
        };
        if healed != tpe {
            l.tpd.get_mut(t).tpe = Some(healed);
            changed.insert(t);
        }
    }
    if let Some(s) = h.missing {
        let name = l.u.symbol(s).name.clone();
        return unsupported(
            l.tpd.span(body),
            format!("quotes referring to {name} of level 0 without a given Type"),
        );
    }
    let mut used = h.used;
    used.sort_by_key(|&(_, at)| at);
    for (tag, at) in h.uses.into_iter().rev() {
        if let Some(message) = typer::unstable_type_witness(l.u, tag) {
            l.report_error(l.tpd.span(at), message);
        }
    }
    Ok(used.into_iter().map(|(tag, _)| tag).collect())
}

impl<'t> Healer<'t> {
    /// Creates the healer of the types with `tags`, of tree `node` first, that checks no references.
    fn new(tags: &'t [(TypeId, TypeId)], node: TNodeId) -> Self {
        Healer { tags, used: Vec::new(), at: (0, 0), uses: Vec::new(), node, defined: None, missing: None }
    }

    /// The healed type of type tree `t` of type `tpe`, `t` made a `TypeTree` if it changes.
    fn retyped(&mut self, l: &mut Lower, t: TNodeId, tpe: TypeId) -> TypeId {
        let healed = self.healed(l.u, tpe);
        if healed != tpe {
            let node = l.tpd.get_mut(t);
            (node.tree, node.sym) = (Tree::TypeTree { inferred: false }, None);
        }
        healed
    }

    /// `t` with the aliases among its parts dealiased and each type of level 0 with a tag `t`
    /// made `t.Underlying` (dotty's `HealType`).
    fn healed(&mut self, u: &mut Universe, t: TypeId) -> TypeId {
        u.map_type(t, &mut |u, x| {
            let tagged = tagged_type(u, x).map(|tagged| tagged.tpe);
            let tag = self.tags.iter().find(|&&(t, _)| Some(t) == tagged).map(|&(_, tag)| tag);
            match *u.ty(x) {
                _ if let Some(tag) = tag => {
                    match self.used.iter_mut().find(|(t, _)| *t == tag) {
                        Some((_, first)) => *first = (*first).min(self.at),
                        None => self.used.push((tag, self.at)),
                    }
                    self.at.1 += 1;
                    self.uses.push((tag, self.node));
                    let underlying = u.intern_name(UNDERLYING);
                    Some(u.intern_type(Type::TypeRef(tag, underlying)))
                }
                Type::Sym(..) | Type::TypeRef(..) => {
                    let aliased =
                        u.referenced_alias(x).filter(|&a| !u.is_match(a)).map(|a| self.healed(u, a));
                    if aliased.is_none()
                        && self.missing.is_none()
                        && let Some(defined) = self.defined
                    {
                        self.missing = inconsistent_root(u, defined, x);
                    }
                    aliased
                }
                _ => None,
            }
        })
    }
}

/// The definition of an earlier level that reference `t` depends on, outside the definitions
/// `defined` (dotty's `levelInconsistentRootOfPath`).
fn inconsistent_root(u: &mut Universe, defined: &FxHashSet<SymbolId>, t: TypeId) -> Option<SymbolId> {
    let outside = |u: &Universe, s| {
        !std::iter::successors(Some(s), |&o| u.symbol(o).owner).any(|o| defined.contains(&o))
    };
    match *u.ty(t) {
        Type::Sym(_, s) if u.is_static_symbol(s) || !outside(u, s) => None,
        Type::Sym(Some(prefix), _) => inconsistent_root(u, defined, prefix),
        Type::Sym(None, s) => {
            let owner = u.symbol(s).owner?;
            match u.symbol(owner).kind {
                Kind::Class => Some(owner),
                _ => Some(s),
            }
        }
        Type::This(c) => u.class_symbol(c).filter(|&c| outside(u, c)),
        _ => None,
    }
}
