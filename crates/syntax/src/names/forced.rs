use super::fresh::FreshNames;
use crate::source::Offset;
use rustc_hash::FxHasher;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// A fresh name made in file `file` at `at` while file `typing` was typed: a body typed there
/// because that file asked for its type.
#[derive(Clone, Hash)]
pub struct Forced {
    typing: usize,
    file: usize,
    at: Offset,
    prefix: String,
}

impl FreshNames {
    /// Notes that file `file` is typed next, `None` once all are.
    pub fn typing(&mut self, file: Option<usize>) {
        self.typing = file;
    }

    /// Records that the next name of `prefix` is made in file `file` at `at`, if another is typed.
    pub fn record_forced(&mut self, file: usize, at: Offset, prefix: &str) {
        if let Some(typing) = self.typing.filter(|&t| t != file) {
            let forced = Forced { typing, file, at, prefix: prefix.to_owned() };
            Arc::make_mut(&mut self.forced).push(forced);
        }
    }

    /// Hashes the names made in one file while another was typed, in order, by the file typed and
    /// the file of the names.
    pub fn forced_hashes(&self) -> BTreeMap<(usize, usize), u64> {
        let mut hashers: BTreeMap<(usize, usize), FxHasher> = BTreeMap::new();
        for forced in self.forced.iter() {
            forced.hash(hashers.entry((forced.typing, forced.file)).or_default());
        }
        hashers.into_iter().map(|(key, hasher)| (key, hasher.finish())).collect()
    }
}
