use std::path::{Path, PathBuf};
use syntax::source::SourceFile;

/// Reads Scala files `files`, each named by its path relative to `sourceroot`, else by its file
/// name; with `position_root`, named in positions by its path relative to the first of those it
/// is under, keeping the other name for TASTy.
pub fn read_all(files: &[String], sourceroot: Option<&Path>, position_root: &[PathBuf]) -> Vec<SourceFile> {
    files
        .iter()
        .map(|f| {
            let path = source_name(f, sourceroot);
            if position_root.is_empty() {
                return SourceFile::new(path, read(f));
            }
            let root = position_root.iter().find(|r| Path::new(f).starts_with(r));
            let root = root.unwrap_or_else(|| super::fail(&format!("{f} is under no position root")));
            let mut file = SourceFile::new(source_name(f, Some(root)), read(f));
            file.tasty_path = Some(path);
            file
        })
        .collect()
}

fn source_name(file: &str, root: Option<&Path>) -> String {
    let path = Path::new(file);
    let name = match root {
        Some(root) => {
            path.strip_prefix(root).unwrap_or_else(|_| super::fail(&format!("{file} is not under {root:?}")))
        }
        None => path.file_name().map_or(path, Path::new),
    };
    name.to_string_lossy().into_owned()
}

fn read(file: &str) -> String {
    std::fs::read_to_string(file).unwrap_or_else(|e| panic!("reading {file}: {e}"))
}
