//! What a run reads besides the sources' text: the library's jars and the sources' paths.

use std::path::{Path, PathBuf};

/// Determines the jars the sources are typed against (`typer::dump::jvm_library_jars`), found as
/// the VM finds its libraries: Scala's standard library unless the sources are it, then the JDK's
/// API as the typer sees it: the TASTy of Scala Native's javalib, checked in, and the JDK
/// declarations (ADR 0146).
pub fn library_jars(scalalib: bool) -> Result<Vec<PathBuf>, String> {
    let scala_library = if scalalib { None } else { Some(libs::scala_library()?) };
    Ok(typer::dump::jvm_library_jars(scala_library, libs::checked_in))
}

/// Determines path `f` from the working directory, the source root (dotty's
/// `SourceFile.relativePath`).
pub fn relative_path(f: &str) -> String {
    let cwd = std::env::current_dir().ok();
    let under = cwd.as_deref().and_then(|cwd| Path::new(f).strip_prefix(cwd).ok());
    under.map_or_else(|| f.to_owned(), |p| p.to_string_lossy().into_owned())
}
