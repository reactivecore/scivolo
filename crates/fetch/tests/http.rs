//! Resolution over HTTP from local servers that serve tests/repo, into caches in the build
//! directory.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use fetch::pom::{Coordinate, Module};
use fetch::repository::{Cache, Repository};
use fetch::resolve::{Request, Root, resolve};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/repo")
}

/// What a test server answers for a path: a status and a body; `None` serves tests/repo.
type Answer = Option<(u16, Vec<u8>)>;

/// A local HTTP server: its address and the request headers it received.
struct Server {
    authority: String,
    headers: Arc<Mutex<Vec<String>>>,
}

/// Serves tests/repo over HTTP on a free port, with `answer` deciding first for each path and the
/// number of times it was asked before.
fn serve(answer: impl Fn(&str, usize) -> Answer + Send + 'static) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let authority = listener.local_addr().unwrap().to_string();
    let headers = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&headers);
    std::thread::spawn(move || {
        let mut asked: HashMap<String, usize> = HashMap::new();
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(&stream);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let path = line.split(' ').nth(1).unwrap_or("/").trim_start_matches('/').to_owned();
            let mut header = String::new();
            while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
                seen.lock().unwrap().push(header.trim().to_owned());
                header.clear();
            }

            let count = asked.entry(path.clone()).or_default();
            let found =
                answer(&path, *count).or_else(|| Some((200, std::fs::read(repo().join(&path)).ok()?)));
            *count += 1;
            let (status, body) = found.unwrap_or((404, Vec::new()));
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nRetry-After: 0\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(&body));
        }
    });
    Server { authority, headers }
}

/// Resolves `root` from `urls` with `cache`; the files by their path in `cache`.
fn fetch(urls: &[&str], root: &str, cache: &Cache) -> Result<Vec<String>, String> {
    let (group, rest) = root.split_once(':').unwrap();
    let (artifact, version) = rest.split_once(':').unwrap();
    let module = Module { group: group.into(), artifact: artifact.into() };
    let coordinate = Coordinate { module, version: version.into() };
    let request = Request { roots: vec![Root { coordinate, transitive: true }], exclusions: Vec::new() };
    let repositories = urls.iter().map(|u| Repository::parse(u)).collect::<Result<Vec<_>, _>>()?;
    let files = resolve(&repositories, cache, &request)?;
    Ok(files.iter().map(|f| f.strip_prefix(&cache.dir).unwrap().to_string_lossy().into_owned()).collect())
}

/// Returns a cache `name` in the build directory, emptied.
fn cache(name: &str) -> Cache {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    Cache { dir, coursier: None, offline: false }
}

/// Returns the cache directory of the files of server `authority`, as user `user`.
fn cached(authority: &str, user: &str) -> String {
    format!("http/{user}{}", authority.replace(':', "%3A"))
}

#[test]
fn downloads_into_the_cache_and_reads_it_offline() {
    let server = serve(|_, _| None);
    let url = format!("http://{}", server.authority);
    let mut cache = cache("http-cache");
    let dir = cached(&server.authority, "");
    let expected: Vec<String> = ["usesbom/1/usesbom-1.jar", "m/2/m-2.jar", "cls/1/cls-1-natives.jar"]
        .iter()
        .chain(&["cls/1/cls-1-tests.jar", "y/1/y-1.jar", "new/1/new-1.jar"])
        .map(|f| format!("{dir}/t/{f}"))
        .collect();
    assert_eq!(fetch(&[&url], "t:usesbom:1", &cache).unwrap(), expected);
    cache.offline = true;
    assert_eq!(fetch(&[&url], "t:usesbom:1", &cache).unwrap(), expected);
    assert!(fetch(&[&url], "t:root:1", &cache).unwrap_err().contains("offline"));
}

#[test]
fn refuses_a_file_whose_checksum_differs_and_accepts_a_missing_or_refused_one() {
    let wrong = b"SHA1(d-1.jar)= 00000000000000000000000000000000000000ff";
    let server = serve(move |path, _| (path == "q/d/1/d-1.jar.sha1").then(|| (200, wrong.to_vec())));
    let cache = cache("http-bad-sha1");
    let url = format!("http://{}", server.authority);
    assert!(fetch(&[&url], "q:t2:1", &cache).unwrap_err().contains("SHA-1 is"));
    assert!(!cache.dir.join(cached(&server.authority, "")).join("q/d/1/d-1.jar").exists());

    let server = serve(|path, _| path.ends_with(".sha1").then(|| (403, Vec::new())));
    let url = format!("http://{}", server.authority);
    assert_eq!(fetch(&[&url], "q:t2:1", &cache).unwrap().len(), 1);
}

#[test]
fn retries_busy_servers_and_passes_over_failing_repositories() {
    let busy = serve(|path, n| (path.ends_with(".jar") && n == 0).then(|| (503, Vec::new())));
    let cache = cache("http-retry");
    assert_eq!(fetch(&[&format!("http://{}", busy.authority)], "q:t2:1", &cache).unwrap().len(), 1);

    let refusing = serve(|_, _| Some((403, Vec::new())));
    let good = serve(|_, _| None);
    let urls = [format!("http://{}", refusing.authority), format!("http://{}", good.authority)];
    let files = fetch(&[&urls[0], &urls[1]], "q:t1:1", &cache).unwrap();
    assert!(files.iter().all(|f| f.starts_with(&cached(&good.authority, ""))));
}

#[test]
fn keeps_the_password_of_a_repository_url_out_of_paths_and_messages() {
    let server = serve(|path, _| path.contains("t2").then(|| (500, Vec::new())));
    let cache = cache("http-password");
    let url = format!("http://alice:s3cret@{}", server.authority);
    let files = fetch(&[&url], "q:d:1", &cache).unwrap();
    assert_eq!(files, [format!("{}/q/d/1/d-1.jar", cached(&server.authority, "alice%40"))]);
    assert!(server.headers.lock().unwrap().iter().any(|h| h.to_lowercase().starts_with("authorization:") && h.ends_with(" Basic YWxpY2U6czNjcmV0")));
    let error = fetch(&[&url], "q:t2:1", &cache).unwrap_err();
    assert!(error.contains("HTTP status 500") && !error.contains("s3cret"), "{error}");
}

#[test]
fn refuses_ivy_repositories_missing_directories_and_remote_snapshots() {
    assert!(matches!(Repository::parse("central"), Ok(Repository::Remote(_))));
    assert!(Repository::parse("ivy2Local").is_err_and(|e| e.contains("Ivy")));
    assert!(Repository::parse("no/such/dir").is_err_and(|e| e.contains("no such directory")));
    let server = serve(|_, _| None);
    let cache = cache("http-snapshot");
    let error = fetch(&[&format!("http://{}", server.authority)], "q:d:1-SNAPSHOT", &cache).unwrap_err();
    assert!(error.contains("-SNAPSHOT versions"), "{error}");
}
