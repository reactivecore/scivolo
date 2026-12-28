//! The TASTy file each tree of a library quote was read from.

use crate::host::Host;
use rustc_hash::FxHashSet;
use tasty::FileId;
use typer::tpd::TNodeId;

impl Host {
    /// Notes that quote `root` was read from TASTy file `file`, with the trees in it outside the
    /// fillings of its holes and other quotes; a tree of quotes of several files has none.
    pub fn note_quote(&mut self, root: TNodeId, file: FileId) {
        self.made.quote_files.insert(root, file);
        let mut seen: FxHashSet<TNodeId> = FxHashSet::default();
        let mut todo = vec![root];
        while let Some(n) = todo.pop() {
            for &c in self.tpd.children(n).iter() {
                let outside = self.made.fillings.contains(&c) || self.made.quote_files.contains_key(&c);
                if outside || !seen.insert(c) {
                    continue;
                }
                let held = self.made.held_files.entry(c).or_insert(Some(file));
                if *held != Some(file) {
                    *held = None;
                }
                todo.push(c);
            }
        }
    }

    /// Finds the TASTy file of the quote whose tree holds `t` outside the fillings of its holes, none
    /// if no quote or quotes of several files hold it.
    pub fn quote_file(&self, t: TNodeId) -> Option<FileId> {
        let root = self.made.quote_files.get(&t).copied();
        root.or_else(|| self.made.held_files.get(&t).copied().flatten())
    }
}
