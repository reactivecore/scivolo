//! The files of a unit's definitions, and the fresh names of the lowering counted per file.

use crate::Lower;
use crate::phases::walk::class_defs;
use rustc_hash::FxHashMap;
use syntax::source::Offset;
use tasty::SymbolId;
use typer::tpd::TNodeId;

/// The files of a unit, empty for a unit of one file.
#[derive(Default)]
pub struct UnitFiles {
    /// The file each top-level class is defined in.
    classes: FxHashMap<SymbolId, usize>,
    /// The offsets the files start at, but the first.
    starts: Vec<Offset>,
}

impl Lower<'_> {
    /// Records the file of each top-level class of typed unit `root`, its files starting at
    /// offsets `starts` but the first.
    pub fn record_files(&mut self, root: TNodeId, starts: &[Offset]) {
        if starts.is_empty() {
            return;
        }
        self.files.starts = starts.to_vec();
        for td in class_defs(self.tpd, root) {
            let Some(class) = self.tpd.sym(td) else { continue };
            let Some(owner) = self.u.symbol(class).owner else { continue };
            if self.u.symbol(owner).is_package() {
                let at = self.tpd.span(td).in_own_source().without_inlined_call().start();
                self.files.classes.insert(class, starts.partition_point(|&s| s <= at));
            }
        }
    }

    /// Converts offset `at` of the unit to its offset in its own file.
    pub fn offset_in_file(&self, at: Offset) -> Offset {
        let starts = &self.files.starts;
        let file = starts.partition_point(|&s| s <= at);
        at - file.checked_sub(1).map_or(0, |i| starts[i])
    }

    /// Determines the index of the file of the unit `s` is defined in, by its top-level class
    /// before lifting local classes.
    pub fn file_of(&self, s: SymbolId) -> usize {
        let mut s = Some(s);
        while let Some(sym) = s {
            if let Some(&file) = self.files.classes.get(&sym) {
                return file;
            }
            s = self.original_owner(sym);
        }
        0
    }

    /// Whether another process compiles the file `s` is defined in.
    pub fn is_left_out(&self, s: SymbolId) -> bool {
        !self.options.left_out.is_empty() && self.options.left_out.binary_search(&self.file_of(s)).is_ok()
    }

    /// Makes `prefix` followed by the next number for it in the file `s` is defined in (dotty's
    /// `FreshNameCreator` of the compilation unit).
    pub fn fresh_name(&mut self, s: SymbolId, prefix: &str) -> String {
        let file = self.file_of(s);
        let name = self.fresh.next_in(file, self.names, prefix);
        self.names.text(name).to_owned()
    }
}
