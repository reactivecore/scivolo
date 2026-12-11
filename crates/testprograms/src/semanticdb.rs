use crate::repository;
use std::path::Path;

/// The directory of the SemanticDB test sources, from the repository root.
const SOURCES: &str = "tests/semanticdb";

/// Lists the Scala files under tests/semanticdb but its `expected` directory, sorted, by their
/// path from the repository root.
pub fn semanticdb_sources() -> Vec<String> {
    let mut files = Vec::new();
    let mut dirs = vec![SOURCES.to_owned()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(repository().join(&dir)).expect(SOURCES) {
            let name = format!("{dir}/{}", entry.expect(SOURCES).file_name().to_string_lossy());
            match repository().join(&name).is_dir() {
                true if name != format!("{SOURCES}/expected") => dirs.push(name),
                false if name.ends_with(".scala") => files.push(name),
                _ => {}
            }
        }
    }
    files.sort();
    files
}

/// Asserts that the SemanticDB file of each of `sources` under directory `out` is the one dotty
/// writes with `-semanticdb-text`, recorded in tests/semanticdb/expected.
pub fn assert_dotty_semanticdb(out: &Path, sources: &[String]) {
    let read = |p: &Path| std::fs::read(p).unwrap_or_else(|e| panic!("reading {p:?}: {e}"));
    for source in sources {
        let file = format!("META-INF/semanticdb/{source}.semanticdb");
        let expected = repository().join(SOURCES).join("expected").join(&file);
        assert!(read(&out.join(&file)) == read(&expected), "{source} differs from {expected:?}");
    }
}
