// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/typer/Typer.scala
//! The `$N$` names of desugaring and typing numbered per file in the order the typer meets them,
//! as dotty's desugaring takes them from the counter of `UniqueName` while it types, and the
//! passing inline accessors `inline$x$iN`, numbered per file and accessed name.

use super::Typer;
use rustc_hash::{FxHashSet, FxHasher};
use std::hash::{Hash, Hasher};
use syntax::ast::{NodeId, Span};
use syntax::names::{FreshCounters, Name};
use syntax::source::Offset;
use tasty::{NameKind, SymbolId};

/// A name met: its file, the counter there that numbers it (0 for `$N$`, the hash of `x` for an
/// accessor's `x$iN`), itself unless only another process met it, and where.
#[derive(Clone)]
pub struct Met {
    pub file: usize,
    pub counter: u64,
    pub name: Option<Name>,
    pub at: Offset,
}

/// A symbol defined with a name met, the file of the name and the name.
pub type UniqueSym = (SymbolId, (usize, Name));

/// The `$N$` names met, in order, and the symbols defined with them.
#[derive(Clone, Default)]
pub struct UniqueOrder {
    pub met: Vec<Met>,
    /// How many names were met when the typing of each file began, then when that of all ended.
    pub typed_from: Vec<usize>,
    seen: FxHashSet<(usize, Name)>,
    pub syms: Vec<UniqueSym>,
}

/// The `$N$` names of a unit's files in the order the typer met them, each the index of its file and
/// its text before the numbering: a later run that starts from them numbers a file alike.
#[derive(Clone, Default)]
pub struct MetUniques(pub Vec<(usize, String)>);

/// The lengths of a `UniqueOrder` at one point.
#[derive(Clone, Copy, PartialEq)]
pub struct UniqueMark {
    met: usize,
    syms: usize,
}

impl UniqueOrder {
    /// Notes that the typing of the next file begins, or that of all ended.
    pub fn begin_file(&mut self) {
        self.typed_from.push(self.met.len());
    }

    pub fn mark(&self) -> UniqueMark {
        UniqueMark { met: self.met.len(), syms: self.syms.len() }
    }

    /// Forgets the names met and the symbols recorded after `mark`.
    pub fn rollback(&mut self, mark: UniqueMark) {
        for met in self.met.drain(mark.met.min(self.met.len())..) {
            met.name.map(|name| self.seen.remove(&(met.file, name)));
        }
        self.syms.truncate(mark.syms);
    }

    /// Adds `met`, unless its name was met before in its file.
    fn meet(&mut self, met: Met) {
        if met.name.is_none_or(|name| self.seen.insert((met.file, name))) {
            self.met.push(met);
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
            self.syms.uniques.meet(Met { file: *file, counter: 0, name: Some(name), at: 0 });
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

    /// Makes `under`, separator `sep` and the next number for both in the file of `span`, the file
    /// entered for library code.
    pub fn fresh_name(&mut self, span: Span, under: &str, sep: &'static str) -> Name {
        let own = self.file_of(span);
        let file = self.fresh.counting_file(span, own, under);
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
            self.syms.uniques.syms.push((sym, (file, name)));
        }
    }

    /// Records `accessor`, named with `unique`, the `x$iN` made for `x`, `accessed`, at `span`.
    pub fn defined_accessor(&mut self, (unique, accessed): (Name, &str), accessor: SymbolId, span: Span) {
        let mut counter = FxHasher::default();
        accessed.hash(&mut counter);
        self.meet_names(span, &[unique], counter.finish());
        let file = self.file_of(span);
        self.syms.uniques.syms.push((accessor, (file, unique)));
    }

    /// Meets `names`, made by the typer at `span`.
    pub fn meet_uniques(&mut self, span: Span, names: &[Name]) {
        self.meet_names(span, names, 0);
    }

    /// Meets `names`, numbered by `counter`, at `span`.
    fn meet_names(&mut self, span: Span, names: &[Name], counter: u64) {
        let file = self.file_of(span);
        for &name in names {
            self.syms.uniques.meet(Met { file, counter, name: Some(name), at: span.start() });
        }
    }
}
