//! Downloads over HTTP into the cache, checked against the repository's SHA-1 checksums.

use std::fs;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use sha1::{Digest, Sha1};
use ureq::{Agent, Body};

/// The longest wait for a connection to a repository or its proxy.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

/// The longest wait for the next bytes of a response.
const READ_TIMEOUT: Duration = Duration::from_secs(60);

/// The largest `.sha1` file read.
const MAX_CHECKSUM_LEN: u64 = 1024;

/// The size of the buffer a download is copied through.
const COPY_BUFFER_LEN: usize = 64 * 1024;

/// Creates the HTTP client for requests through `proxy`, or without one.
pub fn agent(proxy: Option<&str>) -> Result<Agent, String> {
    let proxy = proxy.map(|p| ureq::Proxy::new(p).map_err(|e| format!("proxy {p}: {e}"))).transpose()?;
    let config = Agent::config_builder()
        .proxy(proxy)
        .http_status_as_error(false)
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_per_read(Some(READ_TIMEOUT))
        .user_agent(concat!("scivolo-fetch/", env!("CARGO_PKG_VERSION")))
        .build();
    Ok(config.new_agent())
}

/// Downloads `url` to `dest` and returns whether the server has it. Writes a temporary file
/// beside `dest` and renames it once complete. Refuses the file when `url.sha1` exists and names
/// another checksum, and HTTP statuses other than 200, 404 and 410.
pub fn download(agent: &Agent, url: &str, dest: &Path) -> Result<bool, String> {
    let Some(mut body) = get(agent, url)? else { return Ok(false) };
    let dir = dest.parent().ok_or_else(|| format!("{}: no directory", dest.display()))?;
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let name = dest.file_name().unwrap_or_default().to_string_lossy();
    let part = dir.join(format!(".{name}.part-{}", std::process::id()));

    let result = copy(&mut body, &part, url).and_then(|actual| check(agent, url, &actual));
    match result.and_then(|()| fs::rename(&part, dest).map_err(|e| format!("{}: {e}", dest.display()))) {
        Ok(()) => Ok(true),
        Err(e) => {
            let _ = fs::remove_file(&part);
            Err(e)
        }
    }
}

/// Sends a GET for `url`: its body, or `None` when the server does not have it.
fn get(agent: &Agent, url: &str) -> Result<Option<Body>, String> {
    let response = agent.get(url).call().map_err(|e| format!("{url}: {e}"))?;
    match response.status().as_u16() {
        200 => Ok(Some(response.into_body())),
        404 | 410 => Ok(None),
        status => Err(format!("{url}: HTTP status {status}")),
    }
}

/// Copies `body` to file `to` and returns its SHA-1 checksum in hex.
fn copy(body: &mut Body, to: &Path, url: &str) -> Result<String, String> {
    let mut file = fs::File::create(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let mut reader = body.as_reader();
    let mut hasher = Sha1::new();
    let mut buffer = vec![0; COPY_BUFFER_LEN];
    loop {
        let n = reader.read(&mut buffer).map_err(|e| format!("{url}: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        file.write_all(&buffer[..n]).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Checks checksum `actual` of the file at `url` against `url.sha1`, if the repository has one.
fn check(agent: &Agent, url: &str, actual: &str) -> Result<(), String> {
    let checksum_url = format!("{url}.sha1");
    let Some(mut body) = get(agent, &checksum_url)? else { return Ok(()) };
    let text = body
        .with_config()
        .limit(MAX_CHECKSUM_LEN)
        .read_to_string()
        .map_err(|e| format!("{checksum_url}: {e}"))?;
    let expected = text.split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
    if expected == actual {
        Ok(())
    } else {
        Err(format!("{url}: SHA-1 is {actual}, {checksum_url} says {expected}"))
    }
}
