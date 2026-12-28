//! The directory that holds the files of a process's earlier runs.

use crate::files;
use std::fs::File;
use std::path::{Path, PathBuf};

/// Starts the extension of the directory beside the output that holds the files of the earlier
/// runs; the process id follows it.
const EARLIER_DIR: &str = "earlier";

/// Ends the name of the file beside a directory of earlier runs that its compile locks.
const LOCK: &str = ".lock";

/// Ends the name of the directory beside a directory of earlier runs that holds the outlines of
/// the files the last run suspended.
const OUTLINES: &str = "-outlines";

/// The directory beside an output that holds the files of this process's earlier runs, apart
/// from those of other compiles into the output, and the lock file this process holds while the
/// directory exists; both are removed when dropped.
pub struct EarlierRuns {
    pub dir: PathBuf,
    lock_path: PathBuf,
    written: bool,
    lock: Option<File>,
}

impl EarlierRuns {
    /// Names the directory beside output `out`, inside it if its path ends in no name (`.`, `..`,
    /// `/`), without making it.
    pub fn beside(out: &Path) -> EarlierRuns {
        let name = format!("{EARLIER_DIR}-{}", std::process::id());
        let dir = match out.file_name() {
            Some(_) => out.with_extension(name),
            None => out.join(format!(".{name}")),
        };
        let mut lock_path = dir.clone().into_os_string();
        lock_path.push(LOCK);
        EarlierRuns { dir, lock_path: lock_path.into(), written: false, lock: None }
    }

    /// Replaces the directory's files by `entries`, written on `threads` threads. The first
    /// call locks the lock file and removes the directories that compiles into the same output,
    /// killed, left behind.
    pub fn write(&mut self, entries: &[(String, &[u8])], threads: usize) -> Result<(), String> {
        if !self.written {
            self.written = true;
            remove_abandoned(&self.dir);
            let lock = File::create(&self.lock_path).and_then(|f| f.lock().map(|()| f));
            self.lock = lock.ok();
            if self.lock.is_none() {
                let _ = std::fs::remove_file(&self.lock_path);
            }
        }
        let _ = std::fs::remove_dir_all(&self.dir);
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        files::write(&self.dir, entries, threads)
    }

    /// Replaces the files of the directory of outlines beside the directory by TASTy files
    /// `outlines`, each its path and bytes, written on `threads` threads, after `write`; that
    /// directory, none for no outlines.
    pub fn write_outlines(
        &self,
        outlines: &[(String, Vec<u8>)],
        threads: usize,
    ) -> Result<Option<PathBuf>, String> {
        let dir = outlines_of(&self.dir);
        let _ = std::fs::remove_dir_all(&dir);
        if outlines.is_empty() {
            return Ok(None);
        }
        let entries: Vec<(String, &[u8])> = outlines.iter().map(|(p, b)| (p.clone(), &b[..])).collect();
        files::write(&dir, &entries, threads)?;
        Ok(Some(dir))
    }
}

/// The directory of outlines beside directory of earlier runs `dir`.
fn outlines_of(dir: &Path) -> PathBuf {
    let mut name = dir.as_os_str().to_owned();
    name.push(OUTLINES);
    name.into()
}

impl Drop for EarlierRuns {
    fn drop(&mut self) {
        if self.written {
            let _ = std::fs::remove_dir_all(&self.dir);
            let _ = std::fs::remove_dir_all(outlines_of(&self.dir));
        }
        if let Some(_held) = self.lock.take() {
            let _ = std::fs::remove_file(&self.lock_path);
        }
    }
}

/// Removes the directories of earlier runs beside `dir` of other compiles into its output whose
/// lock files nobody holds, and those lock files.
fn remove_abandoned(dir: &Path) {
    let Some(name) = dir.file_name().and_then(|n| n.to_str()) else { return };
    let prefix = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let parent = dir.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let Ok(entries) = std::fs::read_dir(parent) else { return };
    for path in entries.flatten().map(|e| e.path()) {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { continue };
        if !(name.starts_with(prefix) && name.ends_with(LOCK)) {
            continue;
        }
        let Ok(file) = File::open(&path) else { continue };
        if file.try_lock().is_ok() {
            let _ = std::fs::remove_dir_all(path.with_extension(""));
            let _ = std::fs::remove_dir_all(outlines_of(&path.with_extension("")));
            let _ = std::fs::remove_file(&path);
        }
    }
}
