use super::{Name, Names};
use std::sync::Arc;

/// The counters of the fresh names of each file of a unit, one per prefix (dotty's
/// `FreshNameCreator` of a compilation unit), and the `$N$` names made.
#[derive(Default)]
pub struct FreshNames {
    files: Counters,
    /// The counter of the `$N$` names of all files, renumbered per file after typing.
    unique_count: u32,
    pub uniques: crate::desugar::uniques::Uniques,
}

/// How `FreshNames::next_unique` made a name: the name it is made of, the separator of its kind
/// and its number (dotty's `UniqueNameKind` and `NumberedInfo`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct UniqueName {
    pub under: Name,
    pub sep: &'static str,
    pub num: u32,
}

impl Names {
    /// Determines how the name spelled `text` was made, if `FreshNames::next_unique` made it.
    pub fn made_unique(&self, text: &str) -> Option<UniqueName> {
        let id =
            self.ids.find(super::hash(text), |&id| super::text_of(&self.buf, &self.bounds, id) == text)?;
        self.made.get(&Name(*id)).copied()
    }
}

/// The counters of the prefixed fresh names of a unit at one point.
#[derive(Clone)]
pub struct FreshCounters(Counters);

impl FreshCounters {
    /// Tells whether `self` and `other` are copies of the same counters, no name made between.
    pub fn is_copy_of(&self, other: &FreshCounters) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// The counters of each file, shared between copies until changed.
type Counters = Arc<Vec<Arc<FileCounters>>>;

/// The counter of each prefix of one file's fresh names, shared between copies until changed.
type FileCounters = rustc_hash::FxHashMap<String, u32>;

impl FreshNames {
    /// Makes `prefix` followed by the next number for it in the unit's first file: `_$1`.
    pub fn next(&mut self, names: &mut Names, prefix: &str) -> Name {
        self.next_in(0, names, prefix)
    }

    /// Makes `prefix`, each `<` and `>` replaced by `$`, followed by the next number for it in the
    /// unit's `file`th file (dotty's `UniqueNameKind.mkString` with `str.sanitize`).
    pub fn next_in(&mut self, file: usize, names: &mut Names, prefix: &str) -> Name {
        let prefix = prefix.replace(['<', '>'], "$");
        let n = self.count(file, &prefix);
        names.intern(&format!("{prefix}{n}"))
    }

    /// Makes `under`, each `<` and `>` replaced by `$`, then separator `sep` and the next number for
    /// both in the unit's `file`th file, and records in `names` that it was made so (dotty's
    /// `UniqueNameKind.fresh`): `fileIndex$1` as `fileIndex`, `$` and 1.
    pub fn next_unique(&mut self, file: usize, names: &mut Names, under: &str, sep: &'static str) -> Name {
        let under = under.replace(['<', '>'], "$");
        let num = self.count(file, &format!("{under}{sep}"));
        let name = names.intern(&format!("{under}{sep}{num}"));
        let under = names.intern(&under);
        names.made.entry(name).or_insert(UniqueName { under, sep, num });
        name
    }

    /// Counts one more name made of `prefix` in the unit's `file`th file, giving the count.
    fn count(&mut self, file: usize, prefix: &str) -> u32 {
        let n = Arc::make_mut(self.file_mut(file)).entry(prefix.to_owned()).or_insert(0);
        *n += 1;
        *n
    }

    /// Copies the counters of the prefixed fresh names.
    pub fn counters(&self) -> FreshCounters {
        FreshCounters(self.files.clone())
    }

    /// Resets the counters of the prefixed fresh names to `c`.
    pub fn reset_counters(&mut self, c: FreshCounters) {
        self.files = c.0;
    }

    /// Raises each counter of the prefixed fresh names to at least its value in `c`.
    pub fn raise_counters(&mut self, c: FreshCounters) {
        if Arc::ptr_eq(&self.files, &c.0) {
            return;
        }
        let files = Arc::make_mut(&mut self.files);
        if files.len() < c.0.len() {
            files.resize_with(c.0.len(), Default::default);
        }
        for (file, counters) in files.iter_mut().zip(c.0.iter()) {
            if Arc::ptr_eq(file, counters) {
                continue;
            }
            let file = Arc::make_mut(file);
            for (prefix, &n) in counters.iter() {
                let own = file.entry(prefix.clone()).or_insert(0);
                *own = (*own).max(n);
            }
        }
    }

    /// Makes the next `$N$` (dotty's `UniqueName`).
    pub fn unique(&mut self, names: &mut Names) -> Name {
        self.unique_count += 1;
        let name = names.intern(&format!("${}$", self.unique_count));
        self.uniques.push(name);
        name
    }

    /// Takes the counters of `other`, a single file's, for the unit's `file`th file; raises the
    /// `$N$` counter to at least `other`'s and takes its `$N$` names.
    pub fn include(&mut self, file: usize, other: &FreshNames) {
        *self.file_mut(file) = other.files.first().cloned().unwrap_or_default();
        self.unique_count = self.unique_count.max(other.unique_count);
        self.uniques.include(&other.uniques);
    }

    /// The counters of the unit's `file`th file, to change.
    fn file_mut(&mut self, file: usize) -> &mut Arc<FileCounters> {
        let files = Arc::make_mut(&mut self.files);
        if files.len() <= file {
            files.resize_with(file + 1, Default::default);
        }
        &mut files[file]
    }
}

#[cfg(test)]
mod tests {
    use super::{FreshNames, Names};

    #[test]
    fn reset_and_raise_restore_and_merge_counters() {
        let (mut fresh, mut names) = (FreshNames::default(), Names::default());
        let mut next = |fresh: &mut FreshNames, file, prefix| {
            let name = fresh.next_in(file, &mut names, prefix);
            names.text(name).to_owned()
        };
        next(&mut fresh, 1, "x$");
        let before = fresh.counters();
        next(&mut fresh, 1, "x$");
        next(&mut fresh, 0, "y$");
        let after = fresh.counters();
        fresh.reset_counters(before.clone());
        assert_eq!(next(&mut fresh, 1, "x$"), "x$2");
        fresh.raise_counters(after);
        assert_eq!(next(&mut fresh, 1, "x$"), "x$3");
        assert_eq!(next(&mut fresh, 0, "y$"), "y$2");
        fresh.reset_counters(before);
        assert_eq!(next(&mut fresh, 1, "x$"), "x$2");
    }
}
