//! Maven repositories, the paths of the files in them, and the cache of downloaded files.

mod cache;
mod checksum;
mod credentials;
mod http;
mod properties;
mod proxy;

use std::path::PathBuf;

pub use cache::Cache;
use cache::cache_path;
pub use credentials::{Credentials, load_credentials, parse_credentials};
use proxy::proxy_for;

/// The variable that lists the default repositories.
const REPOSITORIES_VAR: &str = "COURSIER_REPOSITORIES";

/// The URL of Maven Central.
pub const CENTRAL: &str = "https://repo1.maven.org/maven2";

/// The name that stands for Maven Central in a repository list.
const CENTRAL_NAME: &str = "central";

/// The names of Coursier's Ivy repositories, which are not supported.
const IVY_NAMES: [&str; 3] = ["ivy2Local", "ivy2local", "ivy2cache"];

/// The suffix of the versions whose files a repository may replace.
const SNAPSHOT: &str = "-SNAPSHOT";

/// A Maven repository: a directory on this machine, or one served over HTTP.
pub enum Repository {
    Local(PathBuf),
    Remote(Remote),
}

/// A repository served over HTTP: its URL without credentials and trailing `/`, its host, the
/// credentials for that host, and the client that reaches it.
pub struct Remote {
    url: String,
    host: String,
    credentials: Vec<Credentials>,
    agent: ureq::Agent,
}

/// Returns the repositories used unless `--no-default` is given: those `$COURSIER_REPOSITORIES`
/// lists (separated by `|`, or by whitespace if it holds any), else Central.
pub fn default_specs() -> Vec<String> {
    let Ok(value) = std::env::var(REPOSITORIES_VAR) else { return vec![CENTRAL.to_owned()] };
    let parts: Vec<&str> = if value.contains(char::is_whitespace) {
        value.split_whitespace().collect()
    } else {
        value.split('|').collect()
    };
    parts.into_iter().filter(|p| !p.is_empty()).map(str::to_owned).collect()
}

impl Repository {
    /// Reads repository `spec`: `central`; an `http(s)://` URL, reached through the proxy the
    /// environment names for it, with the `user:password@` it may hold or else the matching
    /// `credentials`; a `file://` URL; or a directory. Refuses other URLs, Coursier's Ivy
    /// repositories and directories that do not exist.
    pub fn parse(spec: &str, credentials: &[Credentials]) -> Result<Repository, String> {
        if spec == CENTRAL_NAME {
            return Repository::parse(CENTRAL, credentials);
        }
        if IVY_NAMES.contains(&spec) {
            return Err(format!("repository {spec}: Ivy repositories are not supported"));
        }
        let Some((scheme, rest)) = spec.split_once("://") else { return local(spec) };
        if scheme == "file" {
            return local(rest);
        }
        if scheme != "http" && scheme != "https" {
            return Err(format!("repository {spec}: only http, https and file repositories are supported"));
        }

        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        let (userinfo, host_port) = match authority.rsplit_once('@') {
            Some((u, h)) => (Some(u), h),
            None => (None, authority),
        };
        let host = host_port.rsplit_once(':').map_or(host_port, |(h, _)| h);
        let proxy = proxy_for(scheme, host, |name| std::env::var(name).ok());
        let agent = http::agent(proxy.as_deref(), scheme == "https")?;
        let url = format!("{scheme}://{host_port}/{path}").trim_end_matches('/').to_owned();
        let credentials = match userinfo {
            Some(u) => {
                let (user, password) = u.split_once(':').unwrap_or((u, ""));
                let (user, password) = (user.to_owned(), password.to_owned());
                vec![Credentials {
                    host: host.to_owned(),
                    user,
                    password,
                    realm: None,
                    auto: true,
                    https_only: false,
                }]
            }
            None => credentials.iter().filter(|c| c.matches_host(scheme, host)).cloned().collect(),
        };
        Ok(Repository::Remote(Remote { url, host: host.to_owned(), credentials, agent }))
    }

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
    /// Keeps it under `user@host` when credentials without realm go to the host, as Coursier.
    fn file(&self, path: &str, cache: &Cache) -> Result<Option<PathBuf>, String> {
        let url = format!("{}/{path}", self.url);
        if path.rsplit('/').nth(1).is_some_and(|version| version.ends_with(SNAPSHOT)) {
            return Err(format!("{url}: {SNAPSHOT} versions from remote repositories are not supported"));
        }

        let (scheme, rest) = url.split_once("://").unwrap_or_default();
        let sent = self.credentials.iter().find(|c| c.realm.is_none());
        let user = sent.map_or(String::new(), |c| format!("{}@", c.user));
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

/// Reads a directory repository at `path`; refuses one that does not exist.
fn local(path: &str) -> Result<Repository, String> {
    let dir = PathBuf::from(path);
    if dir.is_dir() {
        Ok(Repository::Local(dir))
    } else {
        Err(format!("repository {path}: no such directory"))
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
