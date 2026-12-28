//! The cache of one jar's NIR files lowered from TASTy, `cache_dir()/tasty-nir/<key>`: `a/B$.nir`
//! for each file of `a/B.tasty`, then `a/B.lowered`; or `a/B.refused` holding why not;
//! and `a/B.unresolved`, the names it refers to that no entry defines, if any.

use super::TastyFiles;
use libimage::cache;
use libs::{BUILD, NATIVE, SCALA, cache_dir};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

/// The name of the file of an entry that holds the path of its jar.
pub const SOURCE: &str = "source";

/// The extension of the files that list the names a TASTy file refers to and its universe lacks.
const UNRESOLVED: &str = "unresolved";

/// What the cache holds for a TASTy file.
pub enum Cached {
    Lowered,
    Refused(String),
    Absent,
}

/// The cache entry of a jar's files lowered from TASTy.
pub struct Cache {
    dir: PathBuf,
}

/// Hashes the canonical path, size and time of `entry` into `h`.
fn hash_entry(entry: &Path, h: &mut DefaultHasher) {
    let meta = std::fs::metadata(entry).ok();
    (entry.canonicalize().ok(), meta.as_ref().map(|m| (m.len(), m.modified().ok()))).hash(h);
}

/// Determines the part of the cache keys that the jars of the universes of `files`, their JDK and
/// declared quirk members, and our build give.
pub fn universe_key(files: &TastyFiles) -> u64 {
    let mut h = DefaultHasher::new();
    (BUILD, SCALA, NATIVE, files.declares_enumeratum()).hash(&mut h);
    files.jars().iter().for_each(|j| hash_entry(j, &mut h));
    if let Some((file, release)) = files.with_jdk(|jdk| jdk.identity()).flatten() {
        hash_entry(&file, &mut h);
        release.hash(&mut h);
    }
    h.finish()
}

impl Cache {
    /// Opens the entry of `jar` read in a universe that gives `universe_key`, keyed with that, the
    /// jar's path, size and time, and marks it used; prunes entries that went unused.
    pub fn open(jar: &Path, universe_key: u64) -> Cache {
        let mut h = DefaultHasher::new();
        universe_key.hash(&mut h);
        hash_entry(jar, &mut h);
        let root = cache_dir().join("tasty-nir");
        if cache::prune_due(&root) {
            cache::prune(&root, cache::UNUSED, cache::is_key);
        }
        let dir = root.join(format!("{:016x}", h.finish()));
        if !dir.exists() {
            put(&dir.join(SOURCE), jar.to_string_lossy().as_bytes());
        }
        cache::touch(&dir);
        Cache { dir }
    }

    /// What the entry holds for the TASTy file of top-level name `tasty` (`a.B`).
    pub fn state(&self, tasty: &str) -> Cached {
        if self.path(tasty, "lowered").exists() {
            return Cached::Lowered;
        }
        match std::fs::read_to_string(self.path(tasty, "refused")) {
            Ok(why) => Cached::Refused(why),
            Err(_) => Cached::Absent,
        }
    }

    /// The cached NIR file of top-level name `top` (`a.B$`).
    pub fn nir(&self, top: &str) -> Option<Vec<u8>> {
        std::fs::read(self.path(top, "nir")).ok()
    }

    /// Records the NIR files `files` (top-level name, bytes) lowered from `tasty`, marked lowered
    /// only once each is written.
    pub fn lowered(&self, tasty: &str, files: &[(String, Vec<u8>)]) {
        if files.iter().all(|(top, bytes)| put(&self.path(top, "nir"), bytes)) {
            put(&self.path(tasty, "lowered"), b"");
        }
    }

    /// Records why `tasty` is not lowered.
    pub fn refused(&self, tasty: &str, why: &str) {
        put(&self.path(tasty, "refused"), why.as_bytes());
    }

    /// Records the top-level names `names` that `tasty` refers to and its universe lacks, before
    /// `lowered` or `refused`.
    pub fn note_unresolved(&self, tasty: &str, names: &[String]) {
        if !names.is_empty() {
            put(&self.path(tasty, UNRESOLVED), names.join("\n").as_bytes());
        }
    }

    /// Reads the names `note_unresolved` recorded for `tasty`.
    pub fn unresolved(&self, tasty: &str) -> Vec<String> {
        let names = std::fs::read_to_string(self.path(tasty, UNRESOLVED)).unwrap_or_default();
        names.lines().map(str::to_owned).collect()
    }

    /// The path of the file of top-level name `top` with extension `ext`.
    fn path(&self, top: &str, ext: &str) -> PathBuf {
        self.dir.join(format!("{}.{ext}", top.replace('.', "/")))
    }
}

/// Writes `bytes` to `path` through a file of its own renamed into place; whether it did, a
/// failure leaving the entry without it.
fn put(path: &Path, bytes: &[u8]) -> bool {
    let staging = PathBuf::from(format!("{}.{}", path.display(), std::process::id()));
    let written =
        path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&staging, bytes));
    let placed = written.and_then(|()| std::fs::rename(&staging, path)).is_ok();
    if !placed {
        let _ = std::fs::remove_file(&staging);
    }
    placed
}
