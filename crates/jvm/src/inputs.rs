//! The jars a run reads: the library's and the class path's.

use libs::deps::{DepOptions, Platform};
use std::path::PathBuf;

/// Determines the class path the sources see: the entries of `cp` that exist, then the jars of
/// the libraries `libraries` names, built for the JVM, and of what they depend on.
pub fn class_path(cp: Vec<PathBuf>, libraries: &DepOptions) -> Result<Vec<PathBuf>, String> {
    let mut cp: Vec<PathBuf> = cp.into_iter().filter(|p| p.exists()).collect();
    cp.extend(libraries.fetch(Platform::Jvm)?);
    Ok(cp)
}

/// Determines the jars the sources are typed against (`typer::dump::jvm_library_jars`), found as
/// the VM finds its libraries: Scala's standard library unless the sources are it, then the JDK's
/// API as the typer sees it: the TASTy of Scala Native's javalib, checked in, and the JDK
/// declarations (ADR 0146).
pub fn library_jars(scalalib: bool) -> Result<Vec<PathBuf>, String> {
    let scala_library = if scalalib { None } else { Some(libs::scala_library()?) };
    Ok(typer::dump::jvm_library_jars(scala_library, libs::checked_in))
}
