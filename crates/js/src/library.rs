use std::path::PathBuf;

/// The class path of a run: its entries in order, and those read from their Java class files.
pub struct ClassPath {
    pub jars: Vec<PathBuf>,
    pub on_the_jvm: Vec<usize>,
}

/// Determines the class path of the `cp` entries, after the JDK's API (the TASTy of Scala Native's
/// javalib, checked in, and the JDK declarations, ADR 0146). Without `dependency_classpath`, the
/// bundled libraries come first: Scala's library, the JDK's API, `scalajs-library`, read from its
/// class files, and last Scala's library built for Scala.js, for the TASTy of its Scala.js classes
/// (`js.internal.UnitOps`). The `cp` entries are read from their class files.
pub fn class_path(cp: &[PathBuf], dependency_classpath: bool) -> Result<ClassPath, String> {
    let jdk = [libs::JAVALIB_TASTY_JAR, libs::JDK_DECLARATIONS_JAR].map(libs::checked_in);
    let (library, on_the_jvm) = if dependency_classpath {
        (jdk.to_vec(), Vec::new())
    } else {
        let mut library = vec![libs::scala_library()?];
        library.extend(jdk);
        library.extend(libs::scala_js_jars()?.into_iter().skip(1));
        let scala_js_library = library.len() - 2;
        (library, vec![0, scala_js_library])
    };
    let on_the_jvm = on_the_jvm.into_iter().chain(library.len()..library.len() + cp.len()).collect();
    Ok(ClassPath { jars: [&library[..], cp].concat(), on_the_jvm })
}
