//! Resolution over HTTP from a local server that serves tests/repo, into a cache in the build
//! directory.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;

use fetch::pom::{Coordinate, Module};
use fetch::repository::{Cache, Repository};
use fetch::resolve::{Request, Root, resolve};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/repo")
}

/// Serves tests/repo over HTTP on a free port and returns its URL; `bad_sha1` gets a wrong
/// `.sha1` file.
fn serve(bad_sha1: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
            let path = line.split(' ').nth(1).unwrap_or("/").trim_start_matches('/').to_owned();
            let body = if path == format!("{bad_sha1}.sha1") {
                Some(b"0000000000000000000000000000000000000000".to_vec())
            } else {
                std::fs::read(repo().join(&path)).ok()
            };
            let (status, body) = match body {
                Some(b) => ("200 OK", b),
                None => ("404 Not Found", Vec::new()),
            };
            let head =
                format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(&body));
        }
    });
    url
}

/// Resolves `root` from `url` with `cache`; the files by their repository path.
fn fetch(url: &str, root: &str, cache: &Cache) -> Result<Vec<String>, String> {
    let (group, rest) = root.split_once(':').unwrap();
    let (artifact, version) = rest.split_once(':').unwrap();
    let module = Module { group: group.into(), artifact: artifact.into() };
    let coordinate = Coordinate { module, version: version.into() };
    let request = Request { roots: vec![Root { coordinate, transitive: true }], exclusions: Vec::new() };
    let files = resolve(&[Repository::parse(url)?], cache, &request)?;
    let root = cached(cache, url);
    Ok(files.iter().map(|f| f.strip_prefix(&root).unwrap().to_string_lossy().into_owned()).collect())
}

/// Returns the directory of the files of `url` in `cache`.
fn cached(cache: &Cache, url: &str) -> PathBuf {
    cache.dir.join("http").join(url.trim_start_matches("http://").replace(':', "%3A"))
}

/// Returns a cache `name` in the build directory, emptied.
fn cache(name: &str) -> Cache {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    Cache { dir, coursier: None, offline: false }
}

#[test]
fn downloads_into_the_cache_and_reads_it_offline() {
    let url = serve("");
    let mut cache = cache("http-cache");
    let expected = [
        "t/usesbom/1/usesbom-1.jar",
        "t/m/2/m-2.jar",
        "t/cls/1/cls-1-natives.jar",
        "t/cls/1/cls-1-tests.jar",
        "t/y/1/y-1.jar",
        "t/new/1/new-1.jar",
    ];
    assert_eq!(fetch(&url, "t:usesbom:1", &cache).unwrap(), expected);
    cache.offline = true;
    assert_eq!(fetch(&url, "t:usesbom:1", &cache).unwrap(), expected);
    assert!(fetch(&url, "t:root:1", &cache).unwrap_err().contains("not found"));
}

#[test]
fn refuses_a_file_whose_checksum_differs() {
    let url = serve("q/d/1/d-1.jar");
    let cache = cache("http-bad-sha1");
    assert!(fetch(&url, "q:t2:1", &cache).unwrap_err().contains("SHA-1 is"));
    assert!(cached(&cache, &url).join("q/d/1/d-1.pom").exists());
    assert!(!cached(&cache, &url).join("q/d/1/d-1.jar").exists());
}
