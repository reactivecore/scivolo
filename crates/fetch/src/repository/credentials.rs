// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/util/jvm/src/main/scala/coursier/credentials/FileCredentials.scala (parse)
//   modules/util/jvm/src/main/scala/coursier/credentials/DirectCredentials.scala (autoMatches)
//   modules/core/shared/src/main/scala/coursier/parse/CredentialsParser.scala
//   modules/cache/jvm/src/main/scala/coursier/cache/CacheEnv.scala (defaultCredentials)

use std::path::{Path, PathBuf};

use super::properties::parse_properties;

/// The variable that holds credentials, or the file that does.
const CREDENTIALS_VAR: &str = "COURSIER_CREDENTIALS";

/// The variable that names Coursier's configuration directory.
const CONFIG_DIR_VAR: &str = "COURSIER_CONFIG_DIR";

/// The credentials file in a configuration directory.
const CREDENTIALS_FILE: &str = "credentials.properties";

/// The directory of further credentials files in a configuration directory.
const CREDENTIALS_DIR: &str = "credentials";

/// A user and password for a repository host, as Coursier's `DirectCredentials`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credentials {
    pub host: String,
    pub user: String,
    pub password: String,
    /// The realm a server must name before they are sent; without one they are sent right away.
    pub realm: Option<String>,
    /// Whether they are sent to every repository on `host` (`auto`, true by default).
    pub auto: bool,
    pub https_only: bool,
}

impl Credentials {
    /// Determines whether they go to a `scheme` URL on `host` whose server named realm `realm`,
    /// as Coursier's `autoMatches`.
    pub fn matches(&self, scheme: &str, host: &str, realm: Option<&str>) -> bool {
        self.matches_host(scheme, host) && self.realm.as_deref().is_none_or(|r| Some(r) == realm)
    }

    /// Determines whether they go to a `scheme` URL on `host` for some realm.
    pub fn matches_host(&self, scheme: &str, host: &str) -> bool {
        let scheme_ok = scheme == "https" || (scheme == "http" && !self.https_only);
        self.auto && scheme_ok && self.host == host
    }

    /// Returns the `Authorization` header value that sends them.
    pub fn header(&self) -> String {
        format!("Basic {}", base64(format!("{}:{}", self.user, self.password).as_bytes()))
    }
}

/// Loads the credentials as Coursier does: from `$COURSIER_CREDENTIALS`, a file path (or
/// `file:` URL) or lines of `host(realm) user:password`; without it from `credentials.properties`
/// and `credentials/*.properties` in Coursier's configuration directories. Refuses entries
/// without password or host.
pub fn load_credentials() -> Result<Vec<Credentials>, String> {
    if let Ok(value) = std::env::var(CREDENTIALS_VAR) {
        let value = value.trim_start();
        if value.starts_with('/') || value.starts_with("file:") {
            let path = value.strip_prefix("file://").or_else(|| value.strip_prefix("file:")).unwrap_or(value);
            return read_file(Path::new(path));
        }
        return parse_credentials(value);
    }
    let mut files = Vec::new();
    for dir in config_dirs() {
        files.push(dir.join(CREDENTIALS_FILE));
        let mut more: Vec<PathBuf> = std::fs::read_dir(dir.join(CREDENTIALS_DIR))
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|e| e == "properties"))
            .filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')))
            .collect();
        more.sort();
        files.extend(more);
    }
    Ok(files.iter().map(|f| read_file(f)).collect::<Result<Vec<_>, _>>()?.concat())
}

/// Reads credentials lines `host(realm) user:password`, the realm optional, as Coursier's
/// `CredentialsParser`; the `--credentials` option takes the same.
pub fn parse_credentials(text: &str) -> Result<Vec<Credentials>, String> {
    let entry = |line: &str| {
        let (target, secret) = line.split_once(' ').ok_or("malformed credentials")?;
        let (user, password) = secret.trim_start().split_once(':').ok_or("malformed credentials")?;
        let (host, realm) = match target.split_once('(') {
            Some((h, r)) => (h, Some(r.strip_suffix(')').ok_or("malformed credentials")?.to_owned())),
            None => (target, None),
        };
        let user = user.to_owned();
        let password = password.to_owned();
        Ok(Credentials { host: host.to_owned(), user, password, realm, auto: true, https_only: false })
    };
    text.lines().map(str::trim_start).filter(|l| !l.is_empty()).map(entry).collect()
}

/// Reads the credentials in properties file `file`, none if it does not exist.
fn read_file(file: &Path) -> Result<Vec<Credentials>, String> {
    let Ok(text) = std::fs::read_to_string(file) else { return Ok(Vec::new()) };
    parse_file(&text, &file.display().to_string())
}

/// Reads the credentials in properties `text` from `origin`: for each `PREFIX.username`,
/// `PREFIX.password` and `PREFIX.host`, optional `PREFIX.realm`, `PREFIX.auto` and
/// `PREFIX.https-only`; the prefixes in sorted order.
fn parse_file(text: &str, origin: &str) -> Result<Vec<Credentials>, String> {
    let props = parse_properties(text);
    let get = |key: String| props.iter().rev().find(|(k, _)| *k == key).map(|(_, v)| v.clone());
    let mut prefixes: Vec<&str> = props.iter().filter_map(|(k, _)| k.strip_suffix(".username")).collect();
    prefixes.sort_unstable();
    prefixes.dedup();
    prefixes
        .into_iter()
        .map(|p| {
            let missing = |what: &str| format!("{origin}: property {p}.{what} not found");
            Ok(Credentials {
                user: get(format!("{p}.username")).unwrap_or_default(),
                password: get(format!("{p}.password")).ok_or_else(|| missing("password"))?,
                host: get(format!("{p}.host")).ok_or_else(|| missing("host"))?,
                realm: get(format!("{p}.realm")),
                auto: get(format!("{p}.auto")).is_none_or(|v| v.eq_ignore_ascii_case("true")),
                https_only: get(format!("{p}.https-only")).is_some_and(|v| v.eq_ignore_ascii_case("true")),
            })
        })
        .collect()
}

/// Determines Coursier's configuration directories: `$COURSIER_CONFIG_DIR`, else its defaults
/// for this OS.
fn config_dirs() -> Vec<PathBuf> {
    if let Some(dir) = std::env::var_os(CONFIG_DIR_VAR) {
        return vec![PathBuf::from(dir)];
    }
    if cfg!(windows) {
        return std::env::var_os("APPDATA")
            .map(|d| PathBuf::from(d).join("Coursier/config"))
            .into_iter()
            .collect();
    }
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return Vec::new() };
    if cfg!(target_os = "macos") {
        return vec![
            home.join("Library/Application Support/Coursier"),
            home.join("Library/Preferences/Coursier"),
        ];
    }
    let config = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from);
    vec![config.join("coursier")]
}

/// Reads the realm of a `WWW-Authenticate: Basic realm="…"` challenge, as Coursier's `BasicRealm`.
pub fn basic_realm(challenge: &str) -> Option<String> {
    let (scheme, params) = challenge.trim().split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }
    params.split(',').find_map(|param| {
        let (name, value) = param.trim().split_once('=')?;
        let value = value.strip_prefix('"')?.strip_suffix('"')?;
        name.eq_ignore_ascii_case("realm").then(|| value.to_owned())
    })
}

/// Encodes `bytes` in base64 with padding.
fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
        for i in 0..4 {
            let digit = DIGITS[(n >> (18 - 6 * i) & 63) as usize] as char;
            out.push(if i <= chunk.len() { digit } else { '=' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_credentials_as_coursier() {
        let inline = parse_credentials("  repo.example.com(Nexus) alice:s3:cret\nother bob:pw").unwrap();
        assert_eq!(inline[0].realm.as_deref(), Some("Nexus"));
        assert_eq!((inline[0].user.as_str(), inline[0].password.as_str()), ("alice", "s3:cret"));
        assert!(
            inline[1].matches("https", "other", None)
                && !inline[0].matches("https", "repo.example.com", None)
        );
        assert!(inline[0].matches("http", "repo.example.com", Some("Nexus")));
        assert!(parse_credentials("nohost").is_err());
    }

    #[test]
    fn reads_credentials_files_as_coursier() {
        let text = "b.username=bob\nb.password=pw\nb.host=h\nb.https-only=true\nb.auto=false\n\
                    a.username=alice\na.password=s3cret\na.host=repo.example.com\na.realm=Nexus\n";
        let creds = parse_file(text, "f").unwrap();
        assert_eq!((creds[0].user.as_str(), creds[0].realm.as_deref()), ("alice", Some("Nexus")));
        assert!(creds[0].auto && !creds[0].https_only && !creds[1].auto && creds[1].https_only);
        assert!(parse_file("x.username=u\nx.host=h", "f").unwrap_err().contains("x.password not found"));
    }

    #[test]
    fn reads_the_realm_of_a_challenge() {
        assert_eq!(basic_realm("Basic realm=\"Sonatype Nexus\"").as_deref(), Some("Sonatype Nexus"));
        assert_eq!(basic_realm("BASIC charset=\"UTF-8\", realm=\"R\"").as_deref(), Some("R"));
        assert_eq!(basic_realm("Bearer realm=\"R\""), None);
    }

    #[test]
    fn encodes_basic_authentication() {
        let c = Credentials {
            host: "h".into(),
            user: "alice".into(),
            password: "s3cret".into(),
            realm: None,
            auto: true,
            https_only: false,
        };
        assert_eq!(c.header(), "Basic YWxpY2U6czNjcmV0");
        assert_eq!(base64(b"ab"), "YWI=");
        assert_eq!(base64(b"a"), "YQ==");
    }
}
