// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/coursier/jvm/src/main/scala/coursier/CoursierEnv.scala (defaultRepositories)
//   modules/coursier/jvm/src/main/scala/coursier/internal/PlatformRepositoryParser.scala

use std::path::PathBuf;

use super::credentials::{Credentials, HTTP, HTTPS};
use super::proxy::proxy_for;
use super::{Remote, Repository, http};

/// The variable that lists the default repositories.
const REPOSITORIES_VAR: &str = "SCIVOLO_FETCH_REPOSITORIES";

/// The URL of Maven Central.
pub const CENTRAL: &str = "https://repo1.maven.org/maven2";

/// The names that stand for Maven Central in a repository list: Central, and the defaults.
const CENTRAL_NAMES: [&str; 2] = ["central", "default"];

/// The names of the local Maven repository, `~/.m2/repository`.
const M2_NAMES: [&str; 2] = ["m2Local", "m2local"];

/// The local Maven repository, relative to the home directory.
const M2_DIR: &str = ".m2/repository";

/// The names of Coursier's Ivy repositories, which are not supported.
const IVY_NAMES: [&str; 4] = ["ivy2Local", "ivy2local", "ivy2cache", "ivy2Cache"];

/// Coursier's other names of repositories, which are not supported: whole names, and prefixes
/// before an argument.
const OTHER_NAMES: [&str; 9] = [
    "jitpack",
    "clojars",
    "jcenter",
    "google",
    "gcs",
    "gcs-eu",
    "gcs-asia",
    "scala-integration",
    "scala-nightlies",
];
const OTHER_PREFIXES: [&str; 10] = [
    "central:",
    "sonatype:",
    "sonatype-s01:",
    "bintray:",
    "bintray-ivy:",
    "typesafe:",
    "sbt-maven:",
    "sbt-plugin:",
    "ivy:",
    "apache:",
];

/// Returns the repositories used unless `--no-default` is given: those `$SCIVOLO_FETCH_REPOSITORIES`
/// lists (separated by `|`, or by whitespace if it holds any), else Central.
pub fn default_specs() -> Vec<String> {
    specs_of(&std::env::var(REPOSITORIES_VAR).unwrap_or_default())
}

/// Splits repository list `value` as [`default_specs`] does; Central if it lists none.
fn specs_of(value: &str) -> Vec<String> {
    let parts: Vec<&str> = if value.contains(char::is_whitespace) {
        value.split_whitespace().collect()
    } else {
        value.split('|').collect()
    };
    let specs: Vec<String> = parts.into_iter().filter(|p| !p.is_empty()).map(str::to_owned).collect();
    if specs.is_empty() { vec![CENTRAL_NAMES[0].to_owned()] } else { specs }
}

/// Reads `defaults`, then `added`, with `credentials`. A default that is refused is left out with
/// a warning, Central standing in when none remains; an added one that is refused is an error.
pub fn parse_all(
    defaults: &[String],
    added: &[String],
    credentials: &[Credentials],
) -> Result<Vec<Repository>, String> {
    let mut repositories = Vec::new();
    for spec in defaults {
        match Repository::parse(spec, credentials) {
            Ok(r) => repositories.push(r),
            Err(e) => eprintln!("warning: ${REPOSITORIES_VAR}: {e}; left out"),
        }
    }
    if repositories.is_empty() && !defaults.is_empty() {
        repositories.push(Repository::parse(CENTRAL, credentials)?);
    }
    for spec in added {
        repositories.push(Repository::parse(spec, credentials)?);
    }
    Ok(repositories)
}

/// Determines whether repository `spec` is served over HTTP, so that credentials may go to it.
pub fn is_remote(spec: &str) -> bool {
    CENTRAL_NAMES.contains(&spec) || spec.starts_with("http://") || spec.starts_with("https://")
}

/// Returns `url` with the password of its `user:password@` left out.
pub fn redact(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else { return url.to_owned() };
    let authority_end = rest.find('/').unwrap_or(rest.len());
    match rest[..authority_end].rsplit_once('@') {
        Some((userinfo, host)) => {
            let user = userinfo.split_once(':').map_or(userinfo, |(u, _)| u);
            format!("{scheme}://{user}@{host}{}", &rest[authority_end..])
        }
        None => url.to_owned(),
    }
}

impl Repository {
    /// Reads repository `spec`:
    /// - `central` or `default`: Maven Central; `m2Local`: `~/.m2/repository`;
    /// - an `http(s)://` URL, reached through the proxy the environment names for it, with the
    ///   `user:password@` it may hold, else the `credentials` for its host;
    /// - a `file://` URL or a directory.
    ///
    /// Refuses other URLs, Coursier's other named repositories, an `@` after the host and
    /// directories that do not exist; a message shows no password.
    pub fn parse(spec: &str, credentials: &[Credentials]) -> Result<Repository, String> {
        let shown = redact(spec);
        if CENTRAL_NAMES.contains(&spec) {
            return Repository::parse(CENTRAL, credentials);
        }
        if M2_NAMES.contains(&spec) {
            let home =
                std::env::var_os("HOME").ok_or_else(|| format!("repository {spec}: HOME is not set"))?;
            return local(&PathBuf::from(home).join(M2_DIR).to_string_lossy());
        }
        if IVY_NAMES.contains(&spec) {
            return Err(format!("repository {spec}: Ivy repositories are not supported"));
        }
        if OTHER_NAMES.contains(&spec) || OTHER_PREFIXES.iter().any(|p| spec.starts_with(p)) {
            return Err(format!(
                "repository {spec}: Coursier's named repositories are not supported; give its URL"
            ));
        }
        let Some((scheme, rest)) = spec.split_once("://") else { return local(spec) };
        if scheme == "file" {
            return local(rest);
        }
        if scheme != HTTP && scheme != HTTPS {
            return Err(format!("repository {shown}: only http, https and file repositories are supported"));
        }

        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        if path.contains('@') {
            return Err(format!(
                "repository {scheme}://…: `@` after the host; percent-encode `/` in a password"
            ));
        }
        let (userinfo, host_port) = match authority.rsplit_once('@') {
            Some((u, h)) => (Some(u), h),
            None => (None, authority),
        };
        let host = host_of(host_port);
        let proxy = proxy_for(scheme, host, |name| std::env::var(name).ok());
        let agent = http::agent(proxy.as_deref(), scheme == HTTPS)?;
        let url = format!("{scheme}://{host_port}/{path}").trim_end_matches('/').to_owned();
        let (cache_user, credentials) = match userinfo.map(|u| u.split_once(':').ok_or(u)) {
            Some(Ok((user, password))) => {
                let (host, user, password) = (host.to_owned(), user.to_owned(), password.to_owned());
                let c = Credentials { host, user, password, realm: None, auto: true, https_only: false };
                (Some(c.user.clone()), vec![c])
            }
            Some(Err(user)) => (Some(user.to_owned()), Vec::new()),
            None => {
                let matching: Vec<Credentials> =
                    credentials.iter().filter(|c| c.matches_host(scheme, host)).cloned().collect();
                (matching.iter().find(|c| c.realm.is_none()).map(|c| c.user.clone()), matching)
            }
        };
        Ok(Repository::Remote(Remote { url, host: host.to_owned(), cache_user, credentials, agent }))
    }
}

/// Returns the host of `host_port`, an IPv6 address with its brackets.
fn host_of(host_port: &str) -> &str {
    match host_port.find(']') {
        Some(end) if host_port.starts_with('[') => &host_port[..=end],
        _ => host_port.split_once(':').map_or(host_port, |(h, _)| h),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_passwords_out_of_messages() {
        assert_eq!(redact("https://alice:s3cret@h:8/m"), "https://alice@h:8/m");
        assert_eq!(redact("http://h/a@b"), "http://h/a@b");
        let error = |spec| Repository::parse(spec, &[]).err().unwrap();
        assert!(!error("htps://alice:s3cret@h/m").contains("s3cret"));
        assert!(!error("https://alice:pa/ss@h/m").contains("ss@"));
        assert!(error("sonatype:snapshots").contains("give its URL"));
    }

    #[test]
    fn reads_repository_lists_as_coursier() {
        assert_eq!(specs_of("ivy2Local|central|https://r/m"), ["ivy2Local", "central", "https://r/m"]);
        assert_eq!(specs_of(" central\n https://r/m "), ["central", "https://r/m"]);
        assert_eq!(specs_of("  "), ["central"]);
        let kept = parse_all(&specs_of("ivy2Local|default"), &[], &[]).unwrap();
        assert_eq!(kept.iter().map(|r| r.to_string()).collect::<Vec<_>>(), [CENTRAL]);
        let none_left = parse_all(&specs_of("ivy2Local"), &[], &[]).unwrap();
        assert_eq!(none_left.iter().map(|r| r.to_string()).collect::<Vec<_>>(), [CENTRAL]);
        assert!(parse_all(&[], &["ivy2Local".into()], &[]).is_err());
    }

    #[test]
    fn reads_hosts_with_ports_and_ipv6_addresses() {
        assert_eq!(
            [host_of("h:8"), host_of("[::1]:8"), host_of("[::1]"), host_of("h")],
            ["h", "[::1]", "[::1]", "h"]
        );
    }
}
