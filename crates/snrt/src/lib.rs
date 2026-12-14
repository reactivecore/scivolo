//! Scala Native's C runtime (posixlib, clib, javalib and parts of nativelib), built as a shared
//! library for the VM to load and as static archives for native executables, one of them with
//! Scala Native's multithreading.

use std::path::{Path, PathBuf};

/// Where the build placed the shared library.
const PATH: &str = env!("SNRT_PATH");

/// Where the build placed the static archives, without and with multithreading.
const ARCHIVE: &str = env!("SNRT_ARCHIVE");
const ARCHIVE_MT: &str = env!("SNRT_ARCHIVE_MT");

/// Locates the shared library: `lib/` of the distribution, else where the build placed it.
pub fn shared_library() -> PathBuf {
    dist::file(&file_name(PATH), PATH)
}

/// Locates the static archive, with `multithreading` the one built with Scala Native's: `lib/aot/`
/// of the distribution, else where the build placed it.
pub fn archive(multithreading: bool) -> PathBuf {
    let built = if multithreading { ARCHIVE_MT } else { ARCHIVE };
    dist::file(&format!("aot/{}", file_name(built)), built)
}

fn file_name(path: &str) -> String {
    Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}
