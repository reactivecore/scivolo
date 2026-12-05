//! The library's jars a run reads.

use std::path::PathBuf;

/// Determines the jars the sources are typed against (`typer::dump::jvm_library_jars`), found as
/// the VM finds its libraries: Scala's standard library unless the sources are it, then the JDK's
/// API as the typer sees it: the TASTy of Scala Native's javalib, checked in, and the JDK
/// declarations (ADR 0146).
pub fn library_jars(scalalib: bool) -> Result<Vec<PathBuf>, String> {
    let scala_library = if scalalib { None } else { Some(libs::scala_library()?) };
    Ok(typer::dump::jvm_library_jars(scala_library, libs::checked_in))
}
