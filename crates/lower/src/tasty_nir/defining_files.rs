//! The TASTy files that define NIR top-level names.

use super::source::Source;
use super::{TastyNir, cache};

/// A file that defines a NIR top-level name.
pub struct DefiningFile {
    /// The index of its source.
    pub source: usize,
    /// The top-level name it is named after.
    pub top: String,
    /// Whether it is a Java class file, not a TASTy file.
    pub java: bool,
}

impl TastyNir {
    /// Finds the TASTy file that defines NIR top-level name `top`, or the Java class file of `top`,
    /// a top-level class without TASTy.
    pub fn defining_file(&mut self, top: &str) -> Option<DefiningFile> {
        let (paths, files) = (&self.source_paths, &self.files);
        let sources = self.sources.get_or_insert_with(|| {
            let key = cache::universe_key(files);
            paths.iter().filter_map(|p| Source::open(p, key)).collect()
        });
        let tasty = tasty_names(top).into_iter().find_map(|name| {
            let rel = format!("{}.tasty", name.replace('.', "/"));
            let at = sources.iter().position(|s| s.holds(&rel))?;
            Some(DefiningFile { source: at, top: name.to_owned(), java: false })
        });
        tasty.or_else(|| {
            let rel = format!("{}.class", top.replace('.', "/"));
            let at = sources.iter().position(|s| s.holds(&rel)).filter(|_| !top.contains('$'))?;
            Some(DefiningFile { source: at, top: top.to_owned(), java: true })
        })
    }

    /// Finds the cache entry of the source `at`, a jar's.
    pub fn cache(&self, at: usize) -> Option<&cache::Cache> {
        self.sources.as_ref()?.get(at)?.cache()
    }
}

/// The top-level names of the TASTy files that may define NIR top-level name `top`, longest
/// first: `a.B$C$` → `a.B$C`, `a.B`.
pub fn tasty_names(top: &str) -> Vec<&str> {
    let name = top.strip_suffix('$').unwrap_or(top);
    let start = name.rfind('.').map_or(0, |i| i + 1);
    let cuts = name[start..].match_indices('$').rev().map(|(i, _)| &name[..start + i]);
    std::iter::once(name).chain(cuts.filter(|n| n.len() > start)).collect()
}
