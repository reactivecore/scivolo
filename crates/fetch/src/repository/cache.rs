// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/paths/src/main/java/coursier/paths/CachePath.java (localFile, escape)

use std::path::PathBuf;

/// The variable that names the cache directory of downloaded files.
const CACHE_VAR: &str = "SCIVOLO_MAVEN_CACHE";

/// Where downloaded files are kept, and whether to download.
pub struct Cache {
    pub dir: PathBuf,
    pub offline: bool,
}

impl Cache {
    /// Locates the cache: `dir` if given, else `$SCIVOLO_MAVEN_CACHE`, else `maven` in scivolo's
    /// cache directory.
    pub fn locate(dir: Option<PathBuf>, offline: bool) -> Cache {
        let dir = dir
            .or_else(|| std::env::var_os(CACHE_VAR).map(PathBuf::from))
            .unwrap_or_else(|| dist::cache_dir().join("maven"));
        Cache { dir, offline }
    }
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
