//! The class and TASTy files of a run, written into a directory or jar.

use jvmgen::ClassBytes;
use std::collections::HashMap;
use std::path::Path;
use syntax::diag::Diagnostics;
use syntax::source::{SourceFile, Sources};
use typer::semanticdb::{self, Occurrences, Settings};

/// Writes `entries` into the jar or directory `out`, the jar's manifest naming `main_class`. The
/// files of a directory are written on `threads` threads, those whose paths differ only in case
/// by one task in entry order, so that on a case-insensitive file system the last of them is
/// left for any thread count; the first failure in the order of the tasks is reported.
pub fn write(
    out: &Path,
    entries: &[(String, &[u8])],
    (main_class, threads): (Option<&str>, usize),
) -> Result<(), String> {
    if out.extension().is_some_and(|e| e == "jar") {
        return jvmgen::jar::write(out, entries, main_class).map_err(|e| format!("writing {out:?}: {e}"));
    }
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

/// Writes the SemanticDB file of each of `sources` with its occurrences, the last of `found`
/// named after it, and its diagnostics among the run's shown `warnings`, as `settings` ask, under
/// the output directory `out` unless they name a target; none into a jar `out` (dotty's
/// `ExtractSemanticDB` and `AppendDiagnostics`).
pub fn write_semanticdb(
    sources: &[SourceFile],
    (mut found, warnings): (Vec<Occurrences>, &Diagnostics),
    settings: &Settings,
    out: &Path,
) -> Result<(), String> {
    if settings.target.is_none() && out.extension().is_some_and(|e| e == "jar") {
        return Ok(());
    }
    let diagnostics = semanticdb::diagnostics_by_source(warnings, &Sources::new(sources)?);
    for (source, diagnostics) in sources.iter().zip(&diagnostics) {
        let last = found.iter().rposition(|o| o.file == source.name);
        let occurrences = last.map(|i| std::mem::take(&mut found[i])).unwrap_or_default();
        let path = semanticdb::file_path(&source.name, settings, out);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("creating {dir:?}: {e}"))?;
        }
        let bytes = semanticdb::TextDocument::of(source, occurrences, diagnostics, settings).bytes();
        std::fs::write(&path, bytes).map_err(|e| format!("writing {path:?}: {e}"))?;
    }
    Ok(())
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

/// Adds dotty's warning for each class of `classes`, in their order, whose name differs only in
/// case from that of an earlier one, the first of its lower-case name; a class of the
/// lexicographically first name gets one such warning at most (dotty's
/// `PostProcessor.warnCaseInsensitiveOverwrite`, where it is reported at that class's
/// position). The warnings have no position. `sources` are the files of the unit.
pub fn warn_case_collisions(classes: &[ClassBytes], sources: &[SourceFile], warnings: &mut Diagnostics) {
    let mut first: HashMap<String, &ClassBytes> = HashMap::new();
    let mut warned: Vec<&str> = Vec::new();
    for class in classes {
        let Some(&earlier) = first.get(&class.name.to_lowercase()) else {
            first.insert(class.name.to_lowercase(), class);
            continue;
        };
        let (c1, c2) = if class.name < earlier.name { (class, earlier) } else { (earlier, class) };
        if c1.name == c2.name || warned.contains(&c1.name.as_str()) {
            continue;
        }
        warned.push(&c1.name);
        let file_name =
            |c: &ClassBytes| sources.get(c.source).map(|s| s.name.rsplit('/').next().unwrap_or(""));
        let addendum = match file_name(c2) {
            Some(name) if c1.source != c2.source => format!(" (defined in {name})"),
            _ => String::new(),
        };
        let nicify = |c: &ClassBytes| c.name.replace('/', ".");
        warnings.warning_unpositioned(format!(
            "Generated class {} differs only in case from {}{addendum}.\n  Such classes will overwrite one \
             another on case-insensitive filesystems.",
            nicify(c1),
            nicify(c2)
        ));
    }
}

/// Determines the class and TASTy files of `classes`, each its path from the output root and its
/// bytes.
pub fn entries(classes: &[ClassBytes]) -> Vec<(String, &[u8])> {
    let class_files = classes.iter().filter(|c| !c.bytes.is_empty());
    let class_files = class_files.map(|c| (format!("{}.class", c.name), &c.bytes[..]));
    let tasty = classes.iter().filter_map(|c| Some((format!("{}.tasty", c.name), &c.tasty.as_ref()?[..])));
    class_files.chain(tasty).collect()
}

#[cfg(test)]
mod tests {
    use super::{case_groups, warn_case_collisions};
    use jvmgen::ClassBytes;
    use syntax::diag::Diagnostics;
    use syntax::source::SourceFile;

    #[test]
    fn paths_differing_only_in_case_are_one_group() {
        let paths = ["p/A.class", "p/B.class", "p/a.class", "P/A.class", "p/b.tasty"];
        assert_eq!(case_groups(paths.into_iter()), [vec![0, 2, 3], vec![1], vec![4]]);
    }

    #[test]
    fn warns_of_class_names_differing_only_in_case() {
        let class = |name: &str, source| ClassBytes {
            name: name.to_owned(),
            bytes: Vec::new(),
            tasty: None,
            source,
            non_local: None,
        };
        let classes = [class("foo", 0), class("Foo", 0), class("p/FOO", 1), class("FOO", 1), class("Bar", 0)];
        let sources = [
            SourceFile::new(String::from("a/Case.scala"), String::new()),
            SourceFile::new(String::from("Other.scala"), String::new()),
        ];
        let mut warnings = Diagnostics::default();
        warn_case_collisions(&classes, &sources, &mut warnings);
        let messages: Vec<&str> = warnings.items.iter().map(|w| w.message.as_str()).collect();
        assert_eq!(messages.len(), 2, "{messages:?}");
        assert!(
            messages[0].starts_with("Generated class Foo differs only in case from foo.\n"),
            "{}",
            messages[0]
        );
        assert!(
            messages[1]
                .starts_with("Generated class FOO differs only in case from foo (defined in Case.scala).")
        );
        assert!(warnings.items.iter().all(|w| w.offset.is_none()));
    }
}
