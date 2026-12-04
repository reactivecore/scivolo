// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/util/jvm/src/main/scala/coursier/credentials/DirectCredentials.scala (autoMatches)

mod parse;
mod properties;

use std::path::{Path, PathBuf};

pub use parse::{basic_realm, parse_credentials};

/// The variable that holds credentials, or the file that does.
const CREDENTIALS_VAR: &str = "SCIVOLO_FETCH_CREDENTIALS";

/// The credentials file in scivolo's configuration directory.
const CREDENTIALS_FILE: &str = "credentials.properties";

/// The name of scivolo's configuration directory.
const CONFIG_DIR: &str = "scivolo";

/// The scheme of repositories reached over TLS.
pub const HTTPS: &str = "https";

/// The scheme of repositories reached over plain HTTP.
pub const HTTP: &str = "http";

/// A user and password for a repository host, as Coursier's `DirectCredentials`.
#[derive(Clone, PartialEq, Eq)]
pub struct Credentials {
    /// The host they are for, without port.
    pub host: String,
    /// The user sent.
    pub user: String,
    /// The password sent.
    pub password: String,
    /// The realm a server must name before they are sent; without one they are sent right away.
    pub realm: Option<String>,
    /// Whether they are sent to every repository on `host` (`auto`, true by default).
    pub auto: bool,
    /// Whether they are kept from plain HTTP repositories.
    pub https_only: bool,
}

impl Credentials {
    /// Determines whether they go to a `scheme` URL on `host`, for some realm, as Coursier's
    /// `autoMatches`.
    pub fn matches_host(&self, scheme: &str, host: &str) -> bool {
        let scheme_ok = scheme == HTTPS || (scheme == HTTP && !self.https_only);
        self.auto && scheme_ok && self.host == host
    }

    /// Determines whether they go to a server that named realm `realm`, or none.
    pub fn fits_realm(&self, realm: Option<&str>) -> bool {
        self.realm.as_deref().is_none_or(|r| Some(r) == realm)
    }

    /// Returns the `Authorization` header value that sends them.
    pub fn header(&self) -> String {
        format!("Basic {}", base64(format!("{}:{}", self.user, self.password).as_bytes()))
    }
}

impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let realm = self.realm.as_ref().map_or(String::new(), |r| format!("({r})"));
        write!(f, "{}{realm} {}:****", self.host, self.user)
    }
}

/// Loads the credentials: from `$SCIVOLO_FETCH_CREDENTIALS`, a file path (or `file:` URL) or
/// lines of `host(realm) user:password`; without it from `credentials.properties` in scivolo's
/// configuration directory. Refuses malformed lines, entries without password or host, and files
/// that exist but cannot be read.
pub fn load_credentials() -> Result<Vec<Credentials>, String> {
    if let Ok(value) = std::env::var(CREDENTIALS_VAR) {
        let value = value.trim_start();
        if value.starts_with('/') || value.starts_with("file:") {
            let path = value.strip_prefix("file://").or_else(|| value.strip_prefix("file:")).unwrap_or(value);
            return read_file(Path::new(path));
        }
        return parse_credentials(value, &format!("${CREDENTIALS_VAR}"));
    }
    config_dir().map_or(Ok(Vec::new()), |dir| read_file(&dir.join(CREDENTIALS_FILE)))
}

/// Reads the credentials in properties file `file`, none if it does not exist.
fn read_file(file: &Path) -> Result<Vec<Credentials>, String> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    parse::parse_file(&text, &file.display().to_string())
}

/// Determines scivolo's configuration directory: `scivolo` in `%APPDATA%` on Windows, in
/// `~/Library/Application Support` on macOS, else in `$XDG_CONFIG_HOME` (if absolute) or
/// `~/.config`.
fn config_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        return std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join(CONFIG_DIR));
    }
    let home = PathBuf::from(std::env::var_os("HOME")?);
    if cfg!(target_os = "macos") {
        return Some(home.join("Library/Application Support").join(CONFIG_DIR));
    }
    let xdg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|d| d.is_absolute());
    Some(xdg.unwrap_or_else(|| home.join(".config")).join(CONFIG_DIR))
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

    fn alice() -> Credentials {
        let (host, user, password) = ("h".into(), "alice".into(), "s3cret".into());
        Credentials { host, user, password, realm: Some("R".into()), auto: true, https_only: true }
    }

    #[test]
    fn matches_hosts_schemes_and_realms_as_coursier() {
        let c = alice();
        assert!(c.matches_host(HTTPS, "h") && !c.matches_host(HTTP, "h") && !c.matches_host(HTTPS, "g"));
        assert!(c.fits_realm(Some("R")) && !c.fits_realm(None) && !c.fits_realm(Some("S")));
        assert!(!Credentials { auto: false, ..alice() }.matches_host(HTTPS, "h"));
    }

    #[test]
    fn encodes_basic_authentication_and_hides_the_password() {
        assert_eq!(alice().header(), "Basic YWxpY2U6czNjcmV0");
        assert_eq!(base64(b"ab"), "YWI=");
        assert_eq!(base64(b"a"), "YQ==");
        assert_eq!(format!("{:?}", alice()), "h(R) alice:****");
    }
}
