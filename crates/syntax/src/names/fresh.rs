use super::forced::{Forced, PrefixHash};
use super::{Name, Names};
use names::name_kinds::UNIQUE;
use std::sync::Arc;

/// The counters of the fresh names of each file of a unit, one per prefix (dotty's
/// `FreshNameCreator` of a compilation unit), and the `$N$` names made.
#[derive(Default)]
pub struct FreshNames {
    files: Counters,
    /// The counter of the `$N$` names of all files, renumbered per file after typing.
    unique_count: u32,
    pub uniques: crate::desugar::uniques::Uniques,
    /// The file whose definitions are typed or expanded.
    pub entered: usize,
    /// The file being typed, in a run of a file group.
    pub typing: Option<usize>,
    /// The names made in one file while another was typed, shared between copies until changed.
    pub forced: Arc<Vec<Forced>>,
    /// The files and prefixes of names the output may read, in a run of a file group.
    pub read: rustc_hash::FxHashSet<(usize, PrefixHash)>,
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
    /// Records that `name` was made, not as a unique name.
    fn record_made_plain(&mut self, name: Name) {
        self.made.insert(name, None);
    }

    /// Records that `name` was made as `made`, unless it was made otherwise.
    fn record_made(&mut self, name: Name, made: UniqueName) {
        let same = *self.made.entry(name).or_insert(Some(made)) == Some(made);
        if !same {
            self.made.insert(name, None);
        }
    }
}

/// The counters of the prefixed fresh names of a unit at one point, and the names made in one file
/// while another was typed.
#[derive(Clone)]
pub struct FreshCounters(Counters, Arc<Vec<Forced>>);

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
        let name = names.intern(&format!("{prefix}{n}"));
        names.record_made_plain(name);
        name
    }

    /// Makes `under`, each `<` and `>` replaced by `$`, then separator `sep` and the next number for
    /// both in the unit's `file`th file, and records in `names` that it was made so (dotty's
    /// `UniqueNameKind.fresh`): `fileIndex$1` as `fileIndex`, `$` and 1.
    pub fn next_unique(&mut self, file: usize, names: &mut Names, under: &str, sep: &'static str) -> Name {
        let under = under.replace(['<', '>'], "$");
        let num = self.count(file, &format!("{under}{sep}"));
        let name = names.intern(&format!("{under}{sep}{num}"));
        let under = names.intern(&under);
        names.record_made(name, UniqueName { under, sep, num });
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
        FreshCounters(self.files.clone(), self.forced.clone())
    }

    /// Resets the counters of the prefixed fresh names to `c`.
    pub fn reset_counters(&mut self, c: FreshCounters) {
        (self.files, self.forced) = (c.0, c.1);
    }

    /// Raises each counter of the prefixed fresh names to at least its value in `c`.
    pub fn raise_counters(&mut self, c: FreshCounters) {
        if Arc::ptr_eq(&self.files, &c.0) {
            return;
        }
        if c.1.len() > self.forced.len() {
            self.forced = c.1;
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

    /// Makes the next `$N$` (dotty's `UniqueName` of the empty name).
    pub fn unique(&mut self, names: &mut Names) -> Name {
        self.unique_count += 1;
        let name = names.intern(&format!("${}$", self.unique_count));
        let under = names.intern("");
        names.record_made(name, UniqueName { under, sep: UNIQUE, num: self.unique_count });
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

    #[test]
    fn names_made_and_written_are_made_and_those_made_in_two_ways_spelled() {
        use crate::{config::Config, parse::Parser, source::SourceFile};
        use names::name_kind::NameKind;
        use names::name_kinds::{CAN_THROW_EVIDENCE, INLINE_SCRUTINEE, UNIQUE};
        let unique = |sep, num| NameKind::unique(sep, num).unwrap();
        let source = SourceFile::new("t", "object A { val `$scrutinee1` = 1; val `_$1` = 2; val `y$9` = 3 }");
        let mut names = Names::default();
        let mut p = Parser::new(&source, &mut names, Config::default());
        p.parse();
        let mut fresh = FreshNames::default();
        let scrutinee = fresh.next_unique(0, &mut names, "", INLINE_SCRUTINEE);
        let made = fresh.next_unique(0, &mut names, "", CAN_THROW_EVIDENCE);
        let again = fresh.next_unique(1, &mut names, "canThrow", UNIQUE);
        fresh.next_in(0, &mut names, "_$");

        let tmp = fresh.unique(&mut names);

        assert_eq!(names.text(scrutinee), "$scrutinee1");
        assert_eq!(names.name_kind("$scrutinee1"), unique(INLINE_SCRUTINEE, 1));
        assert_eq!((made, names.text(again)), (again, "canThrow$1"));
        assert_eq!(names.name_kind("canThrow$1"), unique(UNIQUE, 1));
        assert_eq!(names.name_kind("_$1"), unique("_$", 1));
        assert_eq!(names.name_kind("y$9"), NameKind::Simple);
        assert_eq!((names.text(tmp), names.name_kind("$1$")), ("$1$", unique(UNIQUE, 1)));
    }
}
