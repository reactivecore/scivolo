// Derived from Scala 3.9.0 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   compiler/src/dotty/tools/dotc/classpath/DirectoryClassPath.scala
//! The files of a package's directory on the class path, in the order dotty's package loader
//! reads them.

use super::super::{SymbolId, Universe};
use crate::library::{Archive, Library};
use std::sync::PoisonError;

/// The class and TASTy files and the subdirectories of a package's directory.
pub struct PackageFiles {
    /// The names of the files without extension, each once, in the order of their files sorted
    /// by name (dotty's `JFileDirectoryLookup.listChildren`), with whether a TASTy file has it.
    pub stems: Vec<(String, bool)>,
    /// The names of the subdirectories, the subpackages.
    pub packages: Vec<String>,
}

impl Universe {
    /// Lists the files of package `pkg` as dotty's class path lists them: those of the one
    /// directory of the class path holding it, none if none does. Gives none where dotty's order
    /// is not one directory's: for the root package, a package the JDK, a jar or the library
    /// image holds, a package several directories hold, and a file name not of ASCII, which
    /// dotty sorts by UTF-16 units.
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
        match &holding[..] {
            [] => Some(PackageFiles { stems: Vec::new(), packages: Vec::new() }),
            [d] => listed(d),
            _ => None,
        }
    }
}

/// The files of directory `d` sorted by name, none where one fails to read or is not named in
/// ASCII.
fn listed(d: &std::path::Path) -> Option<PackageFiles> {
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(d).ok()? {
        let entry = entry.ok()?;
        let name = entry.file_name().into_string().ok().filter(|n| n.is_ascii())?;
        entries.push((name, entry.file_type().ok()?.is_dir()));
    }
    entries.sort();
    let mut files = PackageFiles { stems: Vec::new(), packages: Vec::new() };
    for (name, is_dir) in entries {
        let binary = name.strip_suffix(".class").map(|s| (s, false));
        match binary.or_else(|| name.strip_suffix(".tasty").map(|s| (s, true))) {
            _ if is_dir => files.packages.push(name),
            Some((stem, tasty)) => match files.stems.iter_mut().find(|(s, _)| s == stem) {
                Some((_, has)) => *has |= tasty,
                None => files.stems.push((stem.to_owned(), tasty)),
            },
            None => {}
        }
    }
    Some(files)
}
