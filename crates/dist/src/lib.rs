//! Locates the files of an installed distribution (`bin/` holds the programs, `lib/` what they
//! read at run time) and the cache the programs write.

use std::path::PathBuf;

/// Determines the `lib/` directory of the distribution the running program belongs to:
/// `<dir of the program, symlinks resolved>/../lib`, if it exists. A program built in the
/// workspace has none and reads its files from the source and build tree.
pub fn lib_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    let lib = exe.parent()?.parent()?.join("lib");
    lib.is_dir().then_some(lib)
}

/// Determines scivolo's cache directory: `$SCIVOLO_CACHE`, else `scivolo` in the user's cache
/// directory (`$XDG_CACHE_HOME`, `~/Library/Caches` on macOS, else `~/.cache`).
pub fn cache_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("SCIVOLO_CACHE") {
        return PathBuf::from(dir);
    }
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    match std::env::var_os("XDG_CACHE_HOME") {
        Some(xdg) => PathBuf::from(xdg).join("scivolo"),
        None if cfg!(target_os = "macos") => home.join("Library/Caches/scivolo"),
        None => home.join(".cache/scivolo"),
    }
}

/// Determines where file `rel` lives: under the distribution's `lib/` if the program runs from
/// a distribution, else at `dev`, its place in the source or build tree.
pub fn file(rel: &str, dev: impl Into<PathBuf>) -> PathBuf {
    match lib_dir() {
        Some(lib) => lib.join(rel),
        None => dev.into(),
    }
}
