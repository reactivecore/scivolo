//! The numbers of the `$N$` names and passing inline accessors given to their symbols and trees.

use super::Typer;
use super::unique_names::{Met, MetUniques, UniqueSym};
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::FxHashMap;
use syntax::names::Name;
use tasty::{NameKind, SymbolId};

impl Typer<'_> {
    /// Finds the copies inlining made of the symbols `defined`, each with the name of its original.
    fn copies_of_uniques(&self, defined: &[UniqueSym]) -> Vec<UniqueSym> {
        let names: FxHashMap<SymbolId, (usize, Name)> = defined.iter().copied().collect();
        let origins = &self.syms.copy_origins;
        let original = |&copy: &SymbolId| {
            let mut chain = std::iter::successors(origins.get(&copy), |&s| origins.get(s));
            chain.find_map(|s| names.get(s)).map(|&name| (copy, name))
        };
        origins.keys().filter(|s| !names.contains_key(s)).filter_map(original).collect()
    }

    /// Renames the symbols defined with the names met, and the trees that define or refer to them,
    /// to `$1$`, `$2$`, … or `inline$x$i1`, … of their file in the order their names were met;
    /// returns that order of the `$N$` names.
    pub fn renumber_uniques(&mut self) -> MetUniques {
        let order = std::mem::take(&mut self.syms.uniques);
        let desugared = order.met.iter().filter(|m| m.counter == 0);
        let named = desugared.filter_map(|m| Some((m.file, self.text(m.name?).to_owned())));
        let met = MetUniques(named.collect());

        let mut counts: FxHashMap<(usize, u64), u32> = FxHashMap::default();
        let mut numbers: FxHashMap<(usize, Name), (u64, u32)> = FxHashMap::default();
        for &Met { file, counter, name, .. } in &order.met {
            let count = counts.entry((file, counter)).or_default();
            *count += 1;
            name.map(|n| numbers.insert((file, n), (counter, *count)));
        }

        let copies = self.copies_of_uniques(&order.syms);
        let mut syms: FxHashMap<SymbolId, Name> = FxHashMap::default();
        for (s, unique) in order.syms.into_iter().chain(copies) {
            let Some(&(counter, num)) = numbers.get(&unique) else { continue };
            let old = self.u.symbol(s).name.clone();
            let accessor = old.trim_end_matches(|c: char| c.is_ascii_digit());
            let new = if counter == 0 { format!("${num}$") } else { format!("{accessor}{num}") };
            if new == old {
                continue;
            }
            self.u.rename(s, &new);
            if counter == 0 {
                let kind = NameKind::unique(names::name_kinds::UNIQUE, num).unwrap_or_default();
                self.u.set_name_kind(s, kind);
            }
            syms.insert(s, self.name(&new));
        }
        if syms.is_empty() {
            return met;
        }
        for i in 0..self.tpd.len() {
            let t = TNodeId::new(i);
            let Some(&new) = self.tpd.sym(t).and_then(|s| syms.get(&s)) else { continue };
            if let T::Ident { name }
            | T::Select { name, .. }
            | T::Bind { name, .. }
            | T::ValDef { name, .. }
            | T::DefDef { name, .. } = &mut self.tpd.get_mut(t).tree
            {
                name.name = new;
            }
        }
        met
    }
}
