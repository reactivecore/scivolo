// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The `$N$` names of desugaring and typing numbered per file in the order the typer meets them,
//! as dotty's desugaring takes them from the counter of `UniqueName` while it types.

use super::Typer;
use crate::tpd::{TNodeId, Tree as T};
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{NodeId, Span};
use syntax::names::{FreshCounters, Name};
use tasty::{NameKind, SymbolId};

/// The `$N$` names met, in order, with their files, and the symbols defined with them.
#[derive(Clone, Default)]
pub struct UniqueOrder {
    met: Vec<(usize, Name)>,
    seen: FxHashSet<(usize, Name)>,
    syms: Vec<(SymbolId, usize)>,
}

/// The `$N$` names of a unit's files in the order the typer met them, each the index of its file and
/// its text before the numbering: a later run that starts from them numbers a file alike.
#[derive(Clone, Default)]
pub struct MetUniques(Vec<(usize, String)>);

/// The lengths of a `UniqueOrder` at one point.
#[derive(Clone, Copy, PartialEq)]
pub struct UniqueMark {
    met: usize,
    syms: usize,
}

impl UniqueOrder {
    pub fn mark(&self) -> UniqueMark {
        UniqueMark { met: self.met.len(), syms: self.syms.len() }
    }

    /// Forgets the names met and the symbols recorded after `mark`.
    pub fn rollback(&mut self, mark: UniqueMark) {
        for key in self.met.drain(mark.met.min(self.met.len())..) {
            self.seen.remove(&key);
        }
        self.syms.truncate(mark.syms);
    }

    /// Meets `name` of file `file`, unless met before.
    fn meet(&mut self, file: usize, name: Name) {
        if self.seen.insert((file, name)) {
            self.met.push((file, name));
        }
    }
}

/// The `$N$` names met and the counters of the other fresh names at one point.
#[derive(Clone)]
pub struct NameMark {
    uniques: UniqueMark,
    counters: FreshCounters,
}

impl NameMark {
    /// Tells whether no name was met or made between `self` and `other`.
    pub fn is_same(&self, other: &NameMark) -> bool {
        self.uniques == other.uniques && self.counters.is_copy_of(&other.counters)
    }
}

impl Typer<'_> {
    /// Meets the names `met` of an earlier run of the unit, before any other.
    pub fn start_uniques(&mut self, met: &MetUniques) {
        for (file, text) in &met.0 {
            let name = self.name(text);
            self.syms.uniques.meet(*file, name);
        }
    }

    /// Records the fresh names made so far.
    pub fn name_mark(&self) -> NameMark {
        NameMark { uniques: self.syms.uniques.mark(), counters: self.fresh.counters() }
    }

    /// Takes back the fresh names made since `mark`.
    pub fn restore_names(&mut self, mark: NameMark) {
        self.syms.uniques.rollback(mark.uniques);
        self.fresh.reset_counters(mark.counters);
    }

    /// Makes `under`, separator `sep` and the next number for both in the file of `span`.
    pub fn fresh_name(&mut self, span: Span, under: &str, sep: &'static str) -> Name {
        let file = self.file_of(span);
        self.fresh.next_unique(file, self.names, under, sep)
    }

    /// Takes the next number of a context closure parameter named `name` in the file of `span`
    /// (dotty's `ContextFunctionParamName.fresh(name)`).
    pub fn context_param_number(&mut self, span: Span, name: &str) -> u32 {
        let fresh = self.fresh_name(span, name, names::name_kinds::CONTEXT_FUNCTION_PARAM);
        let NameKind::Unique { num, .. } = self.names.name_kind(self.text(fresh)) else {
            unreachable!("a context closure parameter's fresh name is a unique name")
        };
        num
    }

    /// Meets the names of the pattern definition the namer enters at `stat`, if any.
    pub fn enter_uniques(&mut self, stat: NodeId) {
        let span = self.ast.span(stat);
        if let Some(group) = self.fresh.uniques.on_entry(span.start()) {
            let group = group.to_vec();
            self.meet_uniques(span, &group);
        }
    }

    /// Meets the names of the `for` the typer types at `id`, if any.
    pub fn type_uniques(&mut self, id: NodeId) {
        let span = self.ast.span(id);
        if let Some(group) = self.fresh.uniques.on_typing(span.start()) {
            let group = group.to_vec();
            self.meet_uniques(span, &group);
        }
    }

    /// Records `sym`, defined at `span` with `name`, if `name` is a `$N$` name.
    pub fn defined_unique(&mut self, name: Name, sym: SymbolId, span: Span) {
        if self.fresh.uniques.contains(name) {
            self.meet_uniques(span, &[name]);
            let file = self.file_of(span);
            self.syms.uniques.syms.push((sym, file));
        }
    }

    /// Meets `names`, made by the typer at `span`.
    pub fn meet_uniques(&mut self, span: Span, names: &[Name]) {
        let file = self.file_of(span);
        names.iter().for_each(|&n| self.syms.uniques.meet(file, n));
    }

    /// Renames the symbols defined with `$N$` names, and the trees that define or refer to them,
    /// to `$1$`, `$2$`, … of their file in the order their names were met; returns that order.
    pub fn renumber_uniques(&mut self) -> MetUniques {
        let order = std::mem::take(&mut self.syms.uniques);
        let met = MetUniques(order.met.iter().map(|&(file, n)| (file, self.text(n).to_owned())).collect());
        let mut counts: FxHashMap<usize, usize> = FxHashMap::default();
        let mut renamed: FxHashMap<(usize, Name), (Name, u32)> = FxHashMap::default();
        for &(file, n) in &order.met {
            let count = counts.entry(file).or_default();
            *count += 1;
            let new = self.name(&format!("${count}$"));
            if new != n {
                renamed.insert((file, n), (new, *count as u32));
            }
        }
        let mut syms: FxHashMap<SymbolId, (Name, u32)> = FxHashMap::default();
        for (s, file) in order.syms {
            let old = self.name(&self.u.symbol(s).name.clone());
            if let Some(&new) = renamed.get(&(file, old)) {
                syms.insert(s, new);
            }
        }
        if syms.is_empty() {
            return met;
        }
        for (&s, &(new, num)) in &syms {
            let text = self.text(new).to_owned();
            let kind = NameKind::unique(names::name_kinds::UNIQUE, num).unwrap_or_default();
            self.u.rename(s, &text);
            self.u.set_name_kind(s, kind);
        }
        for i in 0..self.tpd.len() {
            let t = TNodeId::new(i);
            let Some(&(new, _)) = self.tpd.sym(t).and_then(|s| syms.get(&s)) else { continue };
            if let T::Ident { name }
            | T::Select { name, .. }
            | T::Bind { name, .. }
            | T::ValDef { name, .. } = &mut self.tpd.get_mut(t).tree
            {
                name.name = new;
            }
        }
        met
    }
}
