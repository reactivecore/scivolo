//! The TASTy file each tree read from a library's quote, and each copy of one, is written in, as
//! dotty's trees keep their source.

use super::{TNodeId, Tpd};
use rustc_hash::FxHashMap;
use tasty::FileId;

/// The files of the trees read from quotes and of their copies.
#[derive(Default)]
pub struct QuoteSources {
    /// The trees read for each quote, by the index of the first and of the one after the last, in
    /// the order they were read.
    read: Vec<(usize, usize, FileId)>,
    copies: FxHashMap<TNodeId, FileId>,
}

impl Tpd {
    /// Notes that the trees made since tree `first` are those of a quote read from `file`.
    pub fn note_quote_source(&mut self, first: usize, file: FileId) {
        let end = self.len();
        self.quote_sources.read.push((first, end, file));
    }

    /// Lists the files quotes were read from.
    pub fn quote_files(&self) -> impl Iterator<Item = &FileId> {
        self.quote_sources.read.iter().map(|(.., file)| file)
    }

    /// Finds the file of the quote `t` or its original is written in, if any.
    pub fn quote_source(&self, t: TNodeId) -> Option<FileId> {
        let QuoteSources { read, copies } = &self.quote_sources;
        if read.is_empty() {
            return None;
        }
        copies.get(&t).copied().or_else(|| {
            let after = read.partition_point(|&(first, ..)| first <= t.index());
            let &(_, end, file) = read.get(after.checked_sub(1)?)?;
            (t.index() < end).then_some(file)
        })
    }

    /// Notes that `t` is written in the quote of `file`.
    pub fn set_quote_source(&mut self, t: TNodeId, file: FileId) {
        self.quote_sources.copies.insert(t, file);
    }

    /// Gives `to` the source of `from`, if it has one.
    pub fn copy_quote_source(&mut self, from: TNodeId, to: TNodeId) {
        if let Some(file) = self.quote_source(from) {
            self.set_quote_source(to, file);
        }
    }
}
