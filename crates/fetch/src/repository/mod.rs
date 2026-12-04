//! Maven repositories, the paths of the files in them, and the cache of downloaded files.

mod cache;
mod http;
mod proxy;

use std::path::PathBuf;

pub use cache::Cache;
use cache::cache_path;
use proxy::proxy_for;

/// The URL of Maven Central.
pub const CENTRAL: &str = "https://repo1.maven.org/maven2";

/// A Maven repository: a directory on this machine, or one served over HTTP.
pub enum Repository {
    Local(PathBuf),
    Remote(Remote),
}

/// A repository served over HTTP: its URL without trailing `/` and the client that reaches it.
pub struct Remote {
    url: String,
    agent: ureq::Agent,
}

impl Repository {
    /// Reads repository `spec`: an `http(s)://` URL, reached through the proxy the environment
    /// names for it; a `file://` URL; or a directory path. Refuses other URLs.
    pub fn parse(spec: &str) -> Result<Repository, String> {
        if let Some(path) = spec.strip_prefix("file://") {
            return Ok(Repository::Local(PathBuf::from(path)));
        }
        let Some((scheme, rest)) = spec.split_once("://") else {
            return Ok(Repository::Local(PathBuf::from(spec)));
        };
        if scheme != "http" && scheme != "https" {
            return Err(format!("repository {spec}: only http, https and file repositories are supported"));
        }

        let authority = rest.split('/').next().unwrap_or_default();
        let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
        let host = host_port.rsplit_once(':').map_or(host_port, |(h, _)| h);
        let proxy = proxy_for(scheme, host, |name| std::env::var(name).ok());
        let agent = http::agent(proxy.as_deref())?;
        Ok(Repository::Remote(Remote { url: spec.trim_end_matches('/').to_owned(), agent }))
    }

    /// Returns the file at repository path `path` on this machine, if the repository has it:
    /// from a directory as it is; from a remote repository out of `cache`, downloaded into it
    /// unless `cache` is offline.
    pub fn file(&self, path: &str, cache: &Cache) -> Result<Option<PathBuf>, String> {
        match self {
            Repository::Local(dir) => {
                let file = dir.join(path);
                Ok(file.is_file().then_some(file))
            }
            Repository::Remote(remote) => {
                let url = format!("{}/{path}", remote.url);
                let rel = cache_path(&url).ok_or_else(|| format!("{url}: not a valid cache path"))?;
                if let Some(file) = cache.dirs().map(|d| d.join(&rel)).find(|f| f.is_file()) {
                    return Ok(Some(file));
                }
                if cache.offline {
                    return Ok(None);
                }
                let dest = cache.dir.join(&rel);
                Ok(http::download(&remote.agent, &url, &dest)?.then_some(dest))
            }
        }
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
