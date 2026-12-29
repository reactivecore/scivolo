//! Reads of definitions that a source defines and the typer has not completed yet.

use super::{Kind, SymbolId, Universe};
use crate::tags::TEMPLATE;
use crate::types::{Type, TypeId};

/// The reads of definitions not completed yet.
#[derive(Default)]
pub struct PlaceholderReads {
    /// The symbols read while `with_placeholder_reads` watches.
    pub watched: Option<Vec<SymbolId>>,
    /// How many such reads there were, watched or not.
    pub count: u64,
}

impl Universe {
    /// Runs `f` and returns its result with the symbols it read before the typer completed them:
    /// the members whose info it read before the info was set, as a script's member defined later
    /// in the source, and the classes whose base classes it read before they had parents.
    pub fn with_placeholder_reads<R>(&mut self, f: impl FnOnce(&mut Universe) -> R) -> (R, Vec<SymbolId>) {
        let outer = self.watch_placeholder_reads();
        let result = f(self);
        (result, self.end_placeholder_watch(outer))
    }

    /// How often a definition was read before the typer completed it; a result computed while it
    /// stays the same read none.
    pub fn placeholder_reads(&self) -> u64 {
        self.dependencies.placeholder_reads.count
    }

    /// Starts to watch the reads `with_placeholder_reads` gives; returns the watch this one
    /// interrupts, for `end_placeholder_watch`.
    pub fn watch_placeholder_reads(&mut self) -> Option<Vec<SymbolId>> {
        self.dependencies.placeholder_reads.watched.replace(Vec::new())
    }

    /// Ends the watch started last, adds its reads to the interrupted watch `outer`, which goes on,
    /// and returns them.
    pub fn end_placeholder_watch(&mut self, outer: Option<Vec<SymbolId>>) -> Vec<SymbolId> {
        let watched = &mut self.dependencies.placeholder_reads.watched;
        let reads = std::mem::replace(watched, outer).unwrap_or_default();
        if let Some(outer) = watched {
            outer.extend_from_slice(&reads);
        }
        reads
    }

    /// Interrupts the watch until `resume_placeholder_watch` gets it back, for the completion of
    /// another definition, whose reads are its own.
    pub fn pause_placeholder_watch(&mut self) -> Option<Vec<SymbolId>> {
        self.dependencies.placeholder_reads.watched.take()
    }

    /// Goes on with the watch `outer` that `pause_placeholder_watch` interrupted.
    pub fn resume_placeholder_watch(&mut self, outer: Option<Vec<SymbolId>>) {
        self.dependencies.placeholder_reads.watched = outer;
    }

    /// Records a read of `sym`'s info `t` if `t` is the placeholder of a symbol other than a class
    /// or package.
    pub fn record_info_read(&mut self, sym: SymbolId, t: TypeId) {
        if matches!(*self.ty(t), Type::Other(TEMPLATE))
            && !matches!(self.symbol(sym).kind, Kind::Package | Kind::Class)
        {
            self.record_placeholder_read(sym);
        }
    }

    /// Records a read of the base classes of class `c` that found classes without parents.
    pub fn record_bases_read(&mut self, c: SymbolId) {
        let Some(open) = self.linearizations.without_parents.get(&c) else { return };
        for s in open.clone() {
            self.record_placeholder_read(s);
        }
    }

    /// Tells whether class `c` is defined by a source and has no parents yet.
    pub fn lacks_parents(&mut self, c: SymbolId) -> bool {
        self.symbol(c).tree.is_none()
            && c != self.defn().any
            && !self.is_from_classfile(c)
            && self.parents(c).is_empty()
    }

    fn record_placeholder_read(&mut self, sym: SymbolId) {
        let reads = &mut self.dependencies.placeholder_reads;
        reads.count += 1;
        if let Some(watched) = &mut reads.watched
            && !watched.contains(&sym)
        {
            watched.push(sym);
        }
    }
}
