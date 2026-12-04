// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/paths/src/main/java/coursier/paths/CachePath.java (localFile, escape)

use std::path::PathBuf;

/// The variable that names the cache directory of downloaded files.
const CACHE_VAR: &str = "SCIVOLO_MAVEN_CACHE";

/// The variable that names Coursier's cache directory.
const COURSIER_CACHE_VAR: &str = "COURSIER_CACHE";

/// The variable that names the user's home directory.
const HOME_VAR: &str = "HOME";

/// The variable that names the user's cache directory on Linux.
const XDG_CACHE_VAR: &str = "XDG_CACHE_HOME";

/// The variable that names the user's local application data on Windows.
const LOCAL_APP_DATA_VAR: &str = "LOCALAPPDATA";

/// Where downloaded files are kept, Coursier's cache that is read too, and whether to download.
pub struct Cache {
    pub dir: PathBuf,
    pub coursier: Option<PathBuf>,
    pub offline: bool,
}

impl Cache {
    /// Locates the cache: `dir` if given, else `$SCIVOLO_MAVEN_CACHE`, else `maven` in scivolo's
    /// cache directory; Coursier's cache (`$COURSIER_CACHE` or its default) if it exists.
    pub fn locate(dir: Option<PathBuf>, offline: bool) -> Cache {
        let dir = dir
            .or_else(|| std::env::var_os(CACHE_VAR).map(PathBuf::from))
            .unwrap_or_else(|| dist::cache_dir().join("maven"));
        Cache { dir, coursier: coursier_cache().filter(|d| d.is_dir()), offline }
    }

    /// Returns the directories to look for a cached file in, this cache's first.
    pub fn dirs(&self) -> impl Iterator<Item = &PathBuf> {
        std::iter::once(&self.dir).chain(&self.coursier)
    }
}

/// Determines Coursier's cache directory: `$COURSIER_CACHE`, else its default for this OS.
fn coursier_cache() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os(COURSIER_CACHE_VAR) {
        return Some(PathBuf::from(dir));
    }
    if cfg!(windows) {
        return std::env::var_os(LOCAL_APP_DATA_VAR).map(|d| PathBuf::from(d).join("Coursier/cache/v1"));
    }
    let home = PathBuf::from(std::env::var_os(HOME_VAR)?);
    Some(match std::env::var_os(XDG_CACHE_VAR) {
        _ if cfg!(target_os = "macos") => home.join("Library/Caches/Coursier/v1"),
        Some(xdg) => PathBuf::from(xdg).join("coursier/v1"),
        None => home.join(".cache/coursier/v1"),
    })
}

/// Determines the path of `url` in a cache, as Coursier's `CachePath.localFile`:
/// `scheme/host/path` with `+`, `:`, `@`, spaces and the like percent-encoded. `None` for a URL
/// without scheme or with `.` or `..` parts.
pub fn cache_path(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    let rest = rest.trim_start_matches('/');
    if rest.split('/').any(|p| p == "." || p == "..") {
        return None;
    }
    Some(format!("{scheme}/{rest}").chars().map(escape).collect())
}

/// The highest character code Coursier's cache keeps as it is, unless it is in [`ESCAPED`].
const MAX_KEPT_CODE: u32 = 128;

/// The characters Coursier's cache percent-encodes.
const ESCAPED: &str = " %$&+,:;=?@<>#";

/// Percent-encodes `c` if Coursier's cache does.
fn escape(c: char) -> String {
    let code = c as u32;
    if code > MAX_KEPT_CODE || ESCAPED.contains(c) { format!("%{code:02X}") } else { c.to_string() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_urls_as_coursier() {
        let url = "https://repo1.maven.org/maven2/org/scala-native/x/3.3.1+0.5.2/x-3.3.1+0.5.2.pom";
        let expected = "https/repo1.maven.org/maven2/org/scala-native/x/3.3.1%2B0.5.2/x-3.3.1%2B0.5.2.pom";
        assert_eq!(cache_path(url).as_deref(), Some(expected));
        assert_eq!(
            cache_path("http://localhost:8080/r/a.pom").as_deref(),
            Some("http/localhost%3A8080/r/a.pom")
        );
        assert_eq!(cache_path("https://h/../a.pom"), None);
    }
}
