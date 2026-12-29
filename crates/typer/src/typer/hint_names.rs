// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/reporting/DidYouMean.scala
//! The names of the unit's symbols and trees, each kept once for the "did you mean" hints.

use crate::symbols::Syms;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::children::Child;
use syntax::ast::{Ast, NodeId, Tree};
use syntax::names::{Name, Names};
use tasty::{SymbolId, Universe};

/// The names of all symbols, brought up to date for each missing name, and those the unit's trees
/// define, gathered for the first one.
#[derive(Default)]
pub struct HintNames {
    symbols: FxHashMap<String, Vec<SymbolId>>,
    /// How many symbols of the universe `symbols` holds.
    seen: u32,
    /// How often the trees define each name, entered or not.
    defined: Option<FxHashMap<Name, usize>>,
}

impl HintNames {
    /// Collects the names `near` keeps of the script symbols `syms`, one for each symbol and each
    /// tree that defines it.
    pub fn of_symbols(&mut self, u: &Universe, syms: &Syms, near: &dyn Fn(&str) -> bool) -> Vec<String> {
        for id in (self.seen..u.next_symbol().0).map(SymbolId) {
            let name = &u.symbol(id).name;
            match self.symbols.get_mut(name) {
                Some(same) => same.push(id),
                None => _ = self.symbols.insert(name.clone(), vec![id]),
            }
        }
        self.seen = u.next_symbol().0;

        let kept = self.symbols.iter().filter(|(name, _)| near(name));
        let named: FxHashSet<SymbolId> = kept.flat_map(|(_, same)| same.iter().copied()).collect();
        if named.is_empty() {
            return Vec::new();
        }
        let trees = syms.by_tree.values().chain(&syms.closure_syms).filter(|s| named.contains(s));
        let flagged = named.iter().filter(|s| syms.flags.contains_key(s));
        flagged.chain(trees).map(|&s| u.symbol(s).name.clone()).collect()
    }

    /// Collects the names `near` keeps of those the trees under `unit` define.
    pub fn of_trees(
        &mut self,
        (ast, unit): (&Ast, NodeId),
        names: &Names,
        near: &dyn Fn(&str) -> bool,
    ) -> Vec<String> {
        let defined = self.defined.get_or_insert_with(|| {
            let mut found = Vec::new();
            definitions(ast, unit, false, &mut found);
            let mut counts = FxHashMap::default();
            found.into_iter().for_each(|n| *counts.entry(n).or_default() += 1);
            counts
        });
        let kept = defined.iter().map(|(&n, &count)| (names.text(n), count)).filter(|&(n, _)| near(n));
        kept.flat_map(|(n, count)| std::iter::repeat_n(n.to_owned(), count)).collect()
    }
}

/// Pushes the names that tree `id` and the trees under it define onto `out`, and those of all
/// identifiers in patterns, not in match type case patterns, whose variables only their case
/// sees; `pat` if `id` is in a pattern.
fn definitions(ast: &Ast, id: NodeId, pat: bool, out: &mut Vec<Name>) {
    if let Tree::MatchTypeTree { .. } = ast.tree(id) {
        for n in ast.child_nodes(id) {
            let parts = match ast.tree(n) {
                Tree::CaseDef { .. } => ast.child_nodes(n),
                _ => vec![n],
            };
            parts.into_iter().for_each(|p| definitions(ast, p, pat, out));
        }
        return;
    }
    let pats: &[NodeId] = match ast.tree(id) {
        Tree::ValDef { name, .. }
        | Tree::DefDef { name, .. }
        | Tree::TypeDef { name, .. }
        | Tree::ModuleDef { name, .. }
        | Tree::Bind { name, .. } => {
            out.push(name.name);
            &[]
        }
        Tree::Ident { name } if pat => {
            out.push(name.name);
            &[]
        }
        Tree::PatDef { pats, .. } => ast.items(*pats),
        Tree::CaseDef { pat, .. } | Tree::GenFrom { pat, .. } | Tree::GenAlias { pat, .. } => {
            std::slice::from_ref(pat)
        }
        _ => &[],
    };
    let mut visit = |n: NodeId| definitions(ast, n, pat || pats.contains(&n), out);
    for &c in ast.children(id).iter() {
        match c {
            Child::Node(n) => visit(n),
            Child::List(l) => ast.items(l).iter().for_each(|&n| visit(n)),
            Child::Clauses(cs) => {
                ast.clause_items(cs).iter().flat_map(|&l| ast.items(l)).for_each(|&n| visit(n))
            }
            Child::Empty | Child::Mods(_) => {}
        }
    }
}
