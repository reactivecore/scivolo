//! The jars and class directories whose TASTy files are lowered.

use super::cache::Cache;
use std::fs::File;
use std::path::{Path, PathBuf};
use zip::ZipArchive;

/// A jar or class directory whose TASTy files are lowered; a jar has a cache entry.
pub enum Source {
    Jar { zip: ZipArchive<File>, cache: Cache },
    Dir(PathBuf),
}

impl Source {
    /// Opens `path`, a directory or a jar cached for universes that give `universe_key`.
    pub fn open(path: &Path, universe_key: u64) -> Option<Source> {
        if path.is_dir() {
            return Some(Source::Dir(path.to_owned()));
        }
        let zip = ZipArchive::new(File::open(path).ok()?).ok()?;
        Some(Source::Jar { zip, cache: Cache::open(path, universe_key) })
    }

    /// Whether the source holds the file at `rel`.
    pub fn holds(&self, rel: &str) -> bool {
        match self {
            Source::Jar { zip, .. } => zip.index_for_name(rel).is_some(),
            Source::Dir(dir) => dir.join(rel).is_file(),
        }
    }

    /// The cache entry, a jar's.
    pub fn cache(&self) -> Option<&Cache> {
        match self {
            Source::Jar { cache, .. } => Some(cache),
            Source::Dir(_) => None,
        }
    }
}
