//! Maven repositories, the paths of the files in them, and the cache of downloaded files.

mod cache;
mod checksum;
mod credentials;
mod http;
mod proxy;
mod spec;

use std::path::PathBuf;

pub use cache::Cache;
use cache::cache_path;
pub use credentials::{Credentials, load_credentials, parse_credentials};
pub use spec::{CENTRAL, default_specs, is_remote, parse_all};

/// The suffix of the versions whose files a repository may replace.
const SNAPSHOT: &str = "-SNAPSHOT";

/// A Maven repository: a directory on this machine, or one served over HTTP.
pub enum Repository {
    Local(PathBuf),
    Remote(Remote),
}

/// A repository served over HTTP: its URL without credentials and trailing `/`, its host, the
/// user its files are cached under, the credentials for its host, and the client that reaches it.
pub struct Remote {
    url: String,
    host: String,
    cache_user: Option<String>,
    credentials: Vec<Credentials>,
    agent: ureq::Agent,
}

impl Repository {
    /// Returns the file at repository path `path` on this machine, if the repository has it:
    /// from a directory as it is; from a remote repository out of `cache`, downloaded into it
    /// unless `cache` is offline. Refuses `-SNAPSHOT` versions from a remote repository.
    pub fn file(&self, path: &str, cache: &Cache) -> Result<Option<PathBuf>, String> {
        match self {
            Repository::Local(dir) => {
                let file = dir.join(path);
                Ok(file.is_file().then_some(file))
            }
            Repository::Remote(remote) => remote.file(path, cache),
        }
    }
}

impl Remote {
    /// Returns the file at repository path `path`, from `cache` or downloaded into it.
    /// Keeps it under `user@host` when the URL names a user or credentials without realm go to
    /// the host, as Coursier.
    fn file(&self, path: &str, cache: &Cache) -> Result<Option<PathBuf>, String> {
        let url = format!("{}/{path}", self.url);
        if path.rsplit('/').nth(1).is_some_and(|version| version.ends_with(SNAPSHOT)) {
            return Err(format!("{url}: {SNAPSHOT} versions from remote repositories are not supported"));
        }

        let (scheme, rest) = url.split_once("://").unwrap_or_default();
        let user = self.cache_user.as_ref().map_or(String::new(), |u| format!("{u}@"));
        let rel = cache_path(&format!("{scheme}://{user}{rest}"))
            .ok_or_else(|| format!("{url}: not a valid cache path"))?;
        let dest = cache.dir.join(&rel);
        if dest.is_file() {
            return Ok(Some(dest));
        }
        if cache.offline {
            return Ok(None);
        }
        let target = http::Target { url: &url, host: &self.host, credentials: &self.credentials };
        Ok(http::download(&self.agent, &target, &dest)?.then_some(dest))
    }
}

impl std::fmt::Display for Repository {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Repository::Local(dir) => write!(f, "file://{}", dir.display()),
            Repository::Remote(remote) => write!(f, "{}", remote.url),
        }
    }
}

/// Determines the repository path of file `name` of `module` at `version`:
/// `group/as/dirs/artifact/version/name`. Refuses parts that are empty, `.` or `..`, or hold `/`,
/// `\`, `:` or control characters.
pub fn file_path(module: &crate::pom::Module, version: &str, name: &str) -> Result<String, String> {
    let mut parts: Vec<&str> = module.group.split('.').collect();
    parts.extend([module.artifact.as_str(), version, name]);
    let bad = |p: &&&str| {
        let p: &str = p;
        p.is_empty()
            || p == "."
            || p == ".."
            || p.chars().any(|c| matches!(c, '/' | '\\' | ':') || c.is_control())
    };
    match parts.iter().find(bad) {
        Some(part) => {
            Err(format!("{}:{}:{version}: invalid path part `{part}`", module.group, module.artifact))
        }
        None => Ok(parts.join("/")),
    }
}
