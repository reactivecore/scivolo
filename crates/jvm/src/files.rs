//! The output files of a run, written into a directory on worker threads.

use crate::ClassBytes;
use std::collections::HashMap;
use std::path::Path;

/// Lists the class and TASTy files of `classes`, each its path from the output root and its
/// bytes.
pub fn class_files(classes: &[ClassBytes]) -> Vec<(String, &[u8])> {
    let class_files = classes.iter().filter(|c| !c.bytes.is_empty());
    let class_files = class_files.map(|c| (format!("{}.class", c.name), &c.bytes[..]));
    let tasty = classes.iter().filter_map(|c| Some((format!("{}.tasty", c.name), &c.tasty.as_ref()?[..])));
    class_files.chain(tasty).collect()
}

/// Writes `entries`, each a path from `out` and its bytes, into directory `out` on `threads`
/// threads. Those whose paths differ only in case are written by one task in entry order, so that
/// on a case-insensitive file system the last of them is left for any thread count; the first
/// failure in the order of the tasks is reported.
pub fn write(out: &Path, entries: &[(String, &[u8])], threads: usize) -> Result<(), String> {
    let write_one = |i: usize| {
        let (name, bytes) = &entries[i];
        let path = out.join(name);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("creating {dir:?}: {e}"))?;
        }
        std::fs::write(&path, bytes).map_err(|e| format!("writing {path:?}: {e}"))
    };
    let groups = case_groups(entries.iter().map(|(name, _)| name.as_str()));
    let write_group = |g: usize| groups[g].iter().try_for_each(|&i| write_one(i));
    typer::workers::run_indexed(threads, groups.len(), write_group).into_iter().collect()
}

/// Groups the indices of `paths` by the path in lower case, each group in index order and the
/// groups in the order of their first index.
fn case_groups<'a>(paths: impl Iterator<Item = &'a str>) -> Vec<Vec<usize>> {
    let (mut groups, mut by_lower): (Vec<Vec<usize>>, HashMap<String, usize>) = Default::default();
    for (i, path) in paths.enumerate() {
        let g = *by_lower.entry(path.to_lowercase()).or_insert(groups.len());
        match groups.get_mut(g) {
            Some(group) => group.push(i),
            None => groups.push(vec![i]),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::case_groups;

    #[test]
    fn paths_differing_only_in_case_are_one_group() {
        let paths = ["p/A.class", "p/B.class", "p/a.class", "P/A.class", "p/b.tasty"];
        assert_eq!(case_groups(paths.into_iter()), [vec![0, 2, 3], vec![1], vec![4]]);
    }
}
