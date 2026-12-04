//! Downloads over HTTP into the cache, checked against the repository's SHA-1 checksums.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha1::{Digest, Sha1};
use ureq::{Agent, Body};

use super::checksum::{parse_checksum, without_leading_zeros};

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
/// refuses plain HTTP, also when a server redirects to it.
pub fn agent(proxy: Option<&str>, https_only: bool) -> Result<Agent, String> {
    let proxy = proxy.map(|p| ureq::Proxy::new(p).map_err(|e| format!("proxy {p}: {e}"))).transpose()?;
    let config = Agent::config_builder()
        .proxy(proxy)
        .https_only(https_only)
        .http_status_as_error(false)
        .timeout_resolve(Some(CONNECT_TIMEOUT))
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_per_read(Some(READ_TIMEOUT))
        .timeout_per_call(Some(REQUEST_TIMEOUT))
        .user_agent(concat!("scivolo-fetch/", env!("CARGO_PKG_VERSION")))
        .build();
    Ok(config.new_agent())
}

/// A URL to fetch and the same without credentials, for messages.
pub struct Url<'a> {
    pub fetched: &'a str,
    pub shown: &'a str,
}

/// Downloads `url` to `dest` and returns whether the server has it. Writes a temporary file
/// beside `dest` and renames it once complete. Refuses the file when `url.sha1` names another
/// checksum; a `.sha1` the server does not give is not checked. Retries busy servers and broken
/// connections; refuses other HTTP statuses than 200, 404 and 410.
pub fn download(agent: &Agent, url: &Url, dest: &Path) -> Result<bool, String> {
    let Some(mut body) = get(agent, url.fetched, url.shown)? else { return Ok(false) };
    let dir = dest.parent().ok_or_else(|| format!("{}: no directory", dest.display()))?;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let part = part_file(dest);

    let result = copy(&mut body, &part, url.shown).and_then(|actual| check(agent, url, &actual));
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

/// Sends a GET for `fetched`: its body, or `None` when the server does not have it. Retries up to
/// [`MAX_ATTEMPTS`] times on 408, 429 and 5xx and on transport errors; messages name `shown`.
fn get(agent: &Agent, fetched: &str, shown: &str) -> Result<Option<Body>, String> {
    let mut wait = RETRY_WAIT;
    for attempt in 1..=MAX_ATTEMPTS {
        let last = attempt == MAX_ATTEMPTS;
        let response = match agent.get(fetched).call() {
            Ok(response) => response,
            Err(e) if last || matches!(e, ureq::Error::RequireHttpsOnly(_)) => {
                return Err(format!("{shown}: {e}"));
            }
            Err(_) => {
                std::thread::sleep(wait);
                wait *= 2;
                continue;
            }
        };
        match response.status().as_u16() {
            200 => return Ok(Some(response.into_body())),
            404 | 410 => return Ok(None),
            401 => return Err(format!("{shown}: HTTP 401, the repository asks for credentials")),
            403 => return Err(format!("{shown}: HTTP 403, the repository refuses access")),
            408 | 429 | 500..=599 if !last => {
                let asked =
                    response.headers().get("retry-after").and_then(|v| v.to_str().ok()?.trim().parse().ok());
                std::thread::sleep(asked.map_or(wait, Duration::from_secs).min(MAX_RETRY_WAIT));
                wait *= 2;
            }
            status => return Err(format!("{shown}: HTTP status {status}")),
        }
    }
    Err(format!("{shown}: no answer after {MAX_ATTEMPTS} attempts"))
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

/// Checks checksum `actual` of the file at `url` against `url.sha1`, if the repository gives one.
fn check(agent: &Agent, url: &Url, actual: &str) -> Result<(), String> {
    let fetched = format!("{}.sha1", url.fetched);
    let shown = format!("{}.sha1", url.shown);
    let Ok(Some(mut body)) = get(agent, &fetched, &shown) else { return Ok(()) };
    let text =
        body.with_config().limit(MAX_CHECKSUM_LEN).read_to_string().map_err(|e| format!("{shown}: {e}"))?;
    let expected = parse_checksum(&text).ok_or_else(|| format!("{shown}: no checksum in it"))?;
    if expected == without_leading_zeros(actual) {
        Ok(())
    } else {
        Err(format!("{}: SHA-1 is {actual}, {shown} says {expected}", url.shown))
    }
}
