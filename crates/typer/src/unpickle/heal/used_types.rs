use crate::tpd::{TNodeId, TaggedType, Tpd, Tree as T, tagged_type};
use rustc_hash::FxHashSet;
use tasty::{Kind, SymbolId, TypeId, Universe};

/// Lists the abstract types of level 0 (`TaggedType`) that the trees `todo` of a quote refer to
/// outside the calls of `splice` and the patterns of splices: the types of their trees, aliases
/// dealiased, and the bounds of the types they define; leaves out static types and those defined
/// in the trees.
pub fn level_zero_types(
    u: &mut Universe,
    tpd: &Tpd,
    splice: SymbolId,
    mut todo: Vec<TNodeId>,
) -> Vec<TaggedType> {
    let (mut defined, mut used, mut seen) = (FxHashSet::default(), Vec::new(), FxHashSet::default());
    while let Some(t) = todo.pop() {
        let node = tpd.get(t);
        let mut types: Vec<TypeId> = node.tpe.into_iter().collect();
        if matches!(node.tree, T::ValDef { .. } | T::DefDef { .. } | T::TypeDef { .. } | T::Bind { .. }) {
            defined.extend(node.sym);
            let bound = node.sym.filter(|&s| u.symbol(s).kind == Kind::Type);
            types.extend(bound.map(|s| u.info(s)));
        }
        while let Some(tpe) = types.pop() {
            let mut aliased = Vec::new();
            u.any_part_mut(tpe, &mut |u, x| {
                let alias = u.quoted_alias(x);
                if alias.is_none_or(|a| u.is_match(a))
                    && let Some(tagged) = tagged_type(u, x)
                    && !used.iter().any(|t: &TaggedType| t.tpe == tagged.tpe)
                {
                    used.push(tagged);
                }
                aliased.extend(alias);
                false
            });
            types.extend(aliased.into_iter().filter(|&a| seen.insert(a)));
        }
        match node.tree {
            T::SplicePattern { typeargs, args, .. } => {
                todo.extend(tpd.items(args).iter().rev());
                todo.extend(tpd.items(typeargs).iter().rev());
            }
            _ if called(tpd, t) == Some(splice) => {}
            _ => todo.extend(tpd.children(t).iter().rev()),
        }
    }
    let within = |u: &Universe, s| {
        std::iter::successors(Some(s), |&o| u.symbol(o).owner).any(|o| defined.contains(&o))
    };
    used.retain(|t| is_level_zero_type(u, t.sym) && !within(u, t.root));
    used
}

/// The method `t` calls with one type argument, `m[T](arg)`.
pub fn called(tpd: &Tpd, t: TNodeId) -> Option<SymbolId> {
    let T::Apply { fun, .. } = *tpd.tree(t) else { return None };
    let T::TypeApply { fun, .. } = *tpd.tree(fun) else { return None };
    tpd.sym(fun)
}

/// Whether `s` is an abstract type that is not static.
fn is_level_zero_type(u: &mut Universe, s: SymbolId) -> bool {
    matches!(u.symbol(s).kind, Kind::Type | Kind::TypeParam)
        && !u.is_static_symbol(s)
        && u.alias_of(s).is_none()
}
