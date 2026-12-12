// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/classpath/DirectoryClassPath.scala
//   compiler/src/dotty/tools/dotc/classpath/AggregateClassPath.scala
//! The files of a package's directories on the class path, in the order dotty's package loader
//! reads them.

use super::super::{SymbolId, Universe};
use crate::library::{Archive, Library};
use std::sync::PoisonError;

/// The class and TASTy files and the subdirectories of a package's directories.
pub struct PackageFiles {
    /// The names of the files without extension, each once, per directory in the order of its
    /// files sorted by name (dotty's `JFileDirectoryLookup.listChildren`), with whether a TASTy
    /// file has it.
    pub stems: Vec<(String, bool)>,
    /// The names of the subdirectories but `META-INF` and those starting with `.`, the
    /// subpackages, each once, in the order of the stems.
    pub packages: Vec<String>,
}

impl Universe {
    /// Lists the files of package `pkg` as dotty's class path lists them: those of the
    /// directories of the class path holding it, in class path order, none if none does. Gives
    /// none where dotty's order is not that of directories: for the root package, a package the
    /// JDK, a jar or the library image holds, and a file name not of ASCII, which dotty sorts by
    /// UTF-16 units.
    pub fn package_files(&self, pkg: SymbolId) -> Option<PackageFiles> {
        let Library::Jars { jars, .. } = &*self.library else { return None };
        let full = self.full_name(pkg).replace('.', "/");
        if full.is_empty() || self.with_jdk(|jdk| jdk.has_package(&full)).unwrap_or_default() {
            return None;
        }
        let dir = format!("{full}/");
        let mut holding = Vec::new();
        for jar in jars {
            match jar {
                Archive::Zip(zip) => {
                    let zip = zip.lock().unwrap_or_else(PoisonError::into_inner);
                    if zip.file_names().any(|n| n.is_ok_and(|n| n.starts_with(&dir))) {
                        return None;
                    }
                }
                Archive::Dir(d) if d.join(&dir).is_dir() => holding.push(d.join(&dir)),
                Archive::Dir(_) => {}
            }
        }
        let mut files = PackageFiles { stems: Vec::new(), packages: Vec::new() };
        for d in holding {
            list_into(&d, &mut files)?;
        }
        Some(files)
    }
}

/// Adds the files of directory `d` sorted by name to `files`, a name listed before kept in its
/// place (dotty's `AggregateClassPath.list`); none where one fails to read or is not named in
/// ASCII.
fn list_into(d: &std::path::Path, files: &mut PackageFiles) -> Option<()> {
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(d).ok()? {
        let entry = entry.ok()?;
        let name = entry.file_name().into_string().ok().filter(|n| n.is_ascii())?;
        entries.push((name, entry.file_type().ok()?.is_dir()));
    }
    entries.sort();
    for (name, is_dir) in entries {
        let binary = name.strip_suffix(".class").map(|s| (s, false));
        match binary.or_else(|| name.strip_suffix(".tasty").map(|s| (s, true))) {
            _ if is_dir => {
                if name != "META-INF" && !name.starts_with('.') && !files.packages.contains(&name) {
                    files.packages.push(name);
                }
            }
            Some((stem, tasty)) => match files.stems.iter_mut().find(|(s, _)| s == stem) {
                Some((_, has)) => *has |= tasty,
                None => files.stems.push((stem.to_owned(), tasty)),
            },
            None => {}
        }
    }
    Some(())
}
