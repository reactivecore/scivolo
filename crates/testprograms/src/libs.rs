use std::path::{Path, PathBuf};

/// The jar of Scala's library.
pub const SCALA_LIBRARY: &str = "scala-library-3.9.0.jar";

/// The checked-in jar of the TASTy of Scala Native's javalib.
pub const JAVALIB_TASTY: &str = "javalib-tasty-0.5.13.jar";

/// The jars of Scala's library and of Scala Native's with the TASTy of javalib.
pub const NATIVE_LIBRARY: [&str; 5] = [
    SCALA_LIBRARY,
    "nativelib_native0.5_3-0.5.13.jar",
    "clib_native0.5_3-0.5.13.jar",
    "posixlib_native0.5_3-0.5.13.jar",
    JAVALIB_TASTY,
];

/// Names the directory `just fetch-libs` puts the library jars into: `SCIVOLO_LIBS`, else
/// `ref/libs`.
pub fn libs_dir() -> PathBuf {
    std::env::var_os("SCIVOLO_LIBS").map_or_else(|| repository().join("ref/libs"), PathBuf::from)
}

/// Locates the jars `names`, each checked in under `libs` or else in `libs_dir`; `None` if one is
/// missing outside CI.
pub fn library(names: &[&str]) -> Option<Vec<PathBuf>> {
    let (checked_in, fetched) = (repository().join("libs"), libs_dir());
    let locate = |name: &&str| {
        let jar = checked_in.join(name);
        if jar.exists() { jar } else { fetched.join(name) }
    };
    present(names.iter().map(locate).collect())
}

/// Returns `jars` if all exist; `None` if one is missing, which panics in CI.
pub fn present(jars: Vec<PathBuf>) -> Option<Vec<PathBuf>> {
    let Some(missing) = jars.iter().find(|j| !j.exists()) else { return Some(jars) };
    assert!(std::env::var_os("CI").is_none(), "{} missing: run `just fetch-libs`", missing.display());
    None
}

/// Names the root of the repository.
pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Reads the upstream version `key` (e.g. `UPSTREAM_SCALA`) from the repository's versions.env.
pub fn upstream(key: &str) -> String {
    let text = std::fs::read_to_string(repository().join("versions.env")).expect("versions.env");
    let value = text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('='));
    value.unwrap_or_else(|| panic!("{key} is not in versions.env")).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jar_names_carry_the_upstream_versions() {
        let (scala, native) = (upstream("UPSTREAM_SCALA"), upstream("UPSTREAM_SCALA_NATIVE"));
        assert_eq!(SCALA_LIBRARY, format!("scala-library-{scala}.jar"));
        assert_eq!(JAVALIB_TASTY, format!("javalib-tasty-{native}.jar"));
        for jar in &NATIVE_LIBRARY[1..4] {
            assert!(jar.ends_with(&format!("_native0.5_3-{native}.jar")), "{jar}");
        }
    }
}
