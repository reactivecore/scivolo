use super::fresh::FreshNames;
use crate::ast::Span;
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

    /// Determines the file the next name of `prefix`, made at `at`, is counted in: `file`, which `at`
    /// lies in, or for library code the file entered (dotty's `ctx.compilationUnit`); records the
    /// name if another file is typed.
    pub fn counting_file(&mut self, at: Span, file: usize, prefix: &str) -> usize {
        let in_unit = at.exists() && !at.is_in_other_source();
        let file = if in_unit { file } else { self.entered };
        if let Some(typing) = self.typing.filter(|&t| t != file) {
            let forced = Forced { typing, file, at: at.start(), prefix: prefix.to_owned() };
            Arc::make_mut(&mut self.forced).push(forced);
        }
        file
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

#[cfg(test)]
mod tests {
    use super::{FreshNames, Span};

    #[test]
    fn counts_names_at_library_code_in_the_file_entered() {
        let mut fresh = FreshNames::default();
        fresh.entered = 2;
        assert_eq!(fresh.counting_file(Span::at(7), 1, "x"), 1);
        assert_eq!(fresh.counting_file(Span::at(7).in_other_source(), 1, "x"), 2);
        assert_eq!(fresh.counting_file(Span::NONE, 0, "x"), 2);
    }

    #[test]
    fn hashes_the_names_of_a_file_made_while_another_is_typed() {
        let hashes = |made: &[(u32, usize)]| {
            let mut fresh = FreshNames::default();
            fresh.typing(Some(0));
            made.iter().for_each(|&(at, file)| _ = fresh.counting_file(Span::at(at), file, "x"));
            fresh.forced_hashes()
        };
        assert!(hashes(&[(1, 0), (2, 0)]).is_empty());
        assert_eq!(hashes(&[(1, 0), (8, 1)]), hashes(&[(8, 1)]));
        assert_ne!(hashes(&[(8, 1), (9, 1)]), hashes(&[(9, 1), (8, 1)]));
    }
}
