// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/cache/jvm/src/main/scala/coursier/cache/CacheUrl.scala (urlConnectionMaybePartial)

//! Downloads over HTTP into the cache, checked against the repository's SHA-1 checksums.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha1::{Digest, Sha1};
use ureq::{Agent, Body};

use super::checksum::{parse_checksum, without_leading_zeros};
use super::credentials::{Credentials, basic_realm};
use super::spec::redact;

/// The longest wait for a host name to resolve or a connection to a repository or its proxy.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// The longest wait for the next bytes of a response.
const READ_TIMEOUT: Duration = Duration::from_secs(60);

/// The longest a single request may take, its body included.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// How often a request is sent when the server is busy, fails, or the connection breaks.
const MAX_ATTEMPTS: u32 = 3;

/// The wait before the second attempt; it doubles for each further one.
const RETRY_WAIT: Duration = Duration::from_secs(1);

/// The longest wait a server's `Retry-After` may ask for.
const MAX_RETRY_WAIT: Duration = Duration::from_secs(30);

/// The largest `.sha1` file read.
const MAX_CHECKSUM_LEN: u64 = 1024;

/// The size of the buffer a download is copied through.
const COPY_BUFFER_LEN: usize = 64 * 1024;

/// Creates the HTTP client for requests through `proxy`, or without one; with `https_only`, it
/// refuses plain HTTP, also when a server redirects to it. A redirect keeps the credentials only
/// to the same host, by the same scheme or to https.
pub fn agent(proxy: Option<&str>, https_only: bool) -> Result<Agent, String> {
    let proxy =
        proxy.map(|p| ureq::Proxy::new(p).map_err(|e| format!("proxy {}: {e}", redact(p)))).transpose()?;
    let config = Agent::config_builder()
        .proxy(proxy)
        .https_only(https_only)
        .redirect_auth_headers(ureq::config::RedirectAuthHeaders::SameHost)
        .http_status_as_error(false)
        .timeout_resolve(Some(CONNECT_TIMEOUT))
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_per_read(Some(READ_TIMEOUT))
        .timeout_per_call(Some(REQUEST_TIMEOUT))
        .user_agent(concat!("scivolo-fetch/", env!("CARGO_PKG_VERSION")))
        .build();
    Ok(config.new_agent())
}

/// A file to fetch.
pub struct Target<'a> {
    /// Its URL, without credentials.
    pub url: &'a str,
    /// The host of the URL.
    pub host: &'a str,
    /// The credentials for the host.
    pub credentials: &'a [Credentials],
}

/// Downloads `target` to `dest` and returns whether the server has it. Writes a temporary file
/// beside `dest` and renames it once complete. Refuses the file when its `.sha1` names another
/// checksum; a `.sha1` the server does not give is not checked. Retries busy servers and broken
/// connections; refuses other HTTP statuses than 200, 404 and 410.
pub fn download(agent: &Agent, target: &Target, dest: &Path) -> Result<bool, String> {
    let Some(mut body) = get(agent, target, target.url)? else { return Ok(false) };
    let dir = dest.parent().ok_or_else(|| format!("{}: no directory", dest.display()))?;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let part = part_file(dest);

    let result = copy(&mut body, &part, target.url).and_then(|actual| check(agent, target, &actual));
    match result.and_then(|()| fs::rename(&part, dest).map_err(|e| format!("{}: {e}", dest.display()))) {
        Ok(()) => Ok(true),
        Err(e) => {
            let _ = fs::remove_file(&part);
            Err(e)
        }
    }
}

/// Returns the temporary file `dest` is written to: beside it, named after this process and thread.
fn part_file(dest: &Path) -> PathBuf {
    let name = dest.file_name().unwrap_or_default().to_string_lossy();
    let thread: String =
        format!("{:?}", std::thread::current().id()).chars().filter(char::is_ascii_digit).collect();
    dest.with_file_name(format!(".{name}.part-{}-{thread}", std::process::id()))
}

/// Sends a GET for `url` of `target`: its body, or `None` when the server does not have it.
///
/// - Credentials: those of `target` without realm go with the first request; after a 401, those
///   for the realm the server names, once.
/// - Retries up to [`MAX_ATTEMPTS`] times on 408, 429 and 5xx and on transport errors.
/// - Refuses 401 and 403 with what was sent, and other statuses than 200, 404 and 410.
fn get(agent: &Agent, target: &Target, url: &str) -> Result<Option<Body>, String> {
    let mut sent = target.credentials.iter().find(|c| c.realm.is_none());
    let mut wait = RETRY_WAIT;
    let mut attempt = 1;
    loop {
        let last = attempt == MAX_ATTEMPTS;
        let mut request = agent.get(url);
        if let Some(c) = sent {
            request = request.header("Authorization", c.header());
        }
        let response = match request.call() {
            Ok(response) => response,
            Err(e) if last || matches!(e, ureq::Error::RequireHttpsOnly(_)) => {
                return Err(format!("{url}: {e}"));
            }
            Err(_) => {
                std::thread::sleep(wait);
                (wait, attempt) = (wait * 2, attempt + 1);
                continue;
            }
        };
        match response.status().as_u16() {
            200 => return Ok(Some(response.into_body())),
            404 | 410 => return Ok(None),
            401 => {
                let realm =
                    response.headers().get("www-authenticate").and_then(|v| basic_realm(v.to_str().ok()?));
                match target.credentials.iter().find(|c| c.fits_realm(realm.as_deref())) {
                    Some(next) if sent.is_none() => sent = Some(next),
                    _ => return Err(unauthorized(target, url, sent, realm.as_deref())),
                }
            }
            403 => {
                let user = sent.map_or(String::new(), |c| format!(" to user {}", c.user));
                return Err(format!("{url}: HTTP 403, the repository refuses access{user}"));
            }
            408 | 429 | 500..=599 if !last => {
                let asked =
                    response.headers().get("retry-after").and_then(|v| v.to_str().ok()?.trim().parse().ok());
                std::thread::sleep(asked.map_or(wait, Duration::from_secs).min(MAX_RETRY_WAIT));
                (wait, attempt) = (wait * 2, attempt + 1);
            }
            status => return Err(format!("{url}: HTTP status {status}")),
        }
    }
}

/// Returns the message for a 401 from `url` after `sent` credentials, the server naming `realm`.
fn unauthorized(target: &Target, url: &str, sent: Option<&Credentials>, realm: Option<&str>) -> String {
    let realm = realm.map_or(String::new(), |r| format!(" (realm \"{r}\")"));
    if let Some(c) = sent {
        return format!("{url}: HTTP 401, the repository refuses the credentials of user {}{realm}", c.user);
    }
    let set = format!("{:?}", target.credentials);
    format!(
        "{url}: HTTP 401, the repository asks for credentials for host {}{realm}; set are {set}; give them in \
         --credentials, $SCIVOLO_FETCH_CREDENTIALS or scivolo's credentials.properties",
        target.host
    )
}

/// Copies `body` to file `to`, synced to disk, and returns its SHA-1 checksum in hex.
fn copy(body: &mut Body, to: &Path, shown: &str) -> Result<String, String> {
    let file_error = |e: std::io::Error| format!("{}: {e}", to.display());
    let mut file = fs::File::create(to).map_err(file_error)?;
    let mut reader = body.as_reader();
    let mut hasher = Sha1::new();
    let mut buffer = vec![0; COPY_BUFFER_LEN];
    loop {
        let n = reader.read(&mut buffer).map_err(|e| format!("{shown}: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        file.write_all(&buffer[..n]).map_err(file_error)?;
    }
    file.sync_all().map_err(file_error)?;
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Checks checksum `actual` of the file of `target` against its `.sha1`, if the repository gives
/// one.
fn check(agent: &Agent, target: &Target, actual: &str) -> Result<(), String> {
    let url = format!("{}.sha1", target.url);
    let Ok(Some(mut body)) = get(agent, target, &url) else { return Ok(()) };
    let text =
        body.with_config().limit(MAX_CHECKSUM_LEN).read_to_string().map_err(|e| format!("{url}: {e}"))?;
    let expected = parse_checksum(&text).ok_or_else(|| format!("{url}: no checksum in it"))?;
    if expected == without_leading_zeros(actual) {
        Ok(())
    } else {
        Err(format!("{}: SHA-1 is {actual}, {url} says {expected}", target.url))
    }
}
