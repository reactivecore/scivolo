use std::path::{Path, PathBuf};

/// Begins the package of each program, followed by its name.
pub const PACKAGE_PREFIX: &str = "program_";

/// Begins the lines of `//> using` directives, which stay above the package clause.
const DIRECTIVE: &str = "//>";

/// The file of a program's `extra` source among its wrapped files.
const EXTRA_FILE: &str = "program_extra.scala";

/// A test program: its name, unique among the programs, its Scala files, and a source added to
/// them as it is, which declares its own package.
pub struct Source {
    pub name: String,
    pub files: Vec<PathBuf>,
    pub extra: Option<String>,
}

/// Names the package the files of program `name` are wrapped in.
pub fn package(name: &str) -> String {
    format!("{PACKAGE_PREFIX}{name}")
}

/// Lists the `.scala` files of `dir`, sorted; none if `dir` does not exist.
pub fn scala_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<PathBuf> = entries
        .map(|e| e.expect("a directory entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "scala"))
        .collect();
    files.sort();
    files
}

/// A program's files wrapped in its package: the program, its sorted `//> using` directives and
/// the wrapped files.
pub struct Wrapped<'s> {
    pub source: &'s Source,
    pub directives: String,
    pub files: Vec<PathBuf>,
}

/// Writes the files of `source` into `dir`, each with the package clause of the program at the
/// start of its first line that is no directive, so that the lines keep their numbers, and its
/// `extra` source beside them.
pub fn wrap<'s>(source: &'s Source, dir: &Path) -> Wrapped<'s> {
    std::fs::create_dir_all(dir).expect("creating the wrapped sources' directory");
    let mut directives = Vec::new();
    let mut files = Vec::new();
    for path in &source.files {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("reading {path:?}: {e}"));
        let head: Vec<&str> = text.lines().take_while(|l| l.starts_with(DIRECTIVE)).collect();
        let at = head.iter().map(|l| l.len() + 1).sum::<usize>().min(text.len());
        directives.extend(head.into_iter().map(str::to_owned));
        let wrapped = format!("{}package {}; {}", &text[..at], package(&source.name), &text[at..]);
        let target = dir.join(path.file_name().expect("a file name"));
        std::fs::write(&target, wrapped).expect("writing a wrapped source");
        files.push(target);
    }
    if let Some(extra) = &source.extra {
        let target = dir.join(EXTRA_FILE);
        std::fs::write(&target, extra).expect("writing a program's extra source");
        files.push(target);
    }
    directives.sort();
    directives.dedup();
    Wrapped { source, directives: directives.join("\n"), files }
}
