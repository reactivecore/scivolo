//! Resolution over HTTP from local servers that serve tests/repo, into caches in the build
//! directory.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;

use fetch::pom::{Coordinate, Module};
use fetch::repository::{Cache, Repository, parse_credentials};
use fetch::resolve::{Artifacts, Request, Root, resolve};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/repo")
}

/// What a test server answers for a path: a status and a body; `None` serves tests/repo.
type Answer = Option<(u16, Vec<u8>)>;

/// The realm the test servers ask credentials for.
const REALM: &str = "Sonatype Nexus Repository Manager";

/// A local HTTP server: its address.
struct Server {
    authority: String,
}

/// Serves tests/repo over HTTP on a free port, with `answer` deciding first for each path, the
/// request's `Authorization` value (empty without) and the number of times the path was asked
/// before; a 401 challenges for realm [`REALM`], a 3xx redirects to the body.
fn serve(answer: impl Fn(&str, &str, usize) -> Answer + Send + 'static) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let authority = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        let mut asked: HashMap<String, usize> = HashMap::new();
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(&stream);
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let path = line.split(' ').nth(1).unwrap_or("/").trim_start_matches('/').to_owned();
            let mut header = String::new();
            let mut auth = String::new();
            while reader.read_line(&mut header).is_ok_and(|n| n > 2) {
                let line = header.trim().to_owned();
                if let Some((name, value)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("authorization")
                {
                    auth = value.trim().to_owned();
                }
                header.clear();
            }

            let count = asked.entry(path.clone()).or_default();
            let found =
                answer(&path, &auth, *count).or_else(|| Some((200, std::fs::read(repo().join(&path)).ok()?)));
            *count += 1;
            let (status, body) = found.unwrap_or((404, Vec::new()));
            let (extra, body) = match status {
                401 => (format!("WWW-Authenticate: Basic realm=\"{REALM}\"\r\n"), body),
                300..=399 => (format!("Location: {}\r\n", String::from_utf8_lossy(&body)), Vec::new()),
                _ => (String::new(), body),
            };
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nRetry-After: 0\r\n{extra}Connection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(&body));
        }
    });
    Server { authority }
}

/// Resolves `root` from `urls` with `cache`; the files by their path in `cache`.
fn fetch(urls: &[&str], root: &str, cache: &Cache) -> Result<Vec<String>, String> {
    fetch_with(urls, "", root, cache)
}

/// Resolves `root` from `urls` with `cache` and the `credentials` lines; the files by their path
/// in `cache`.
fn fetch_with(urls: &[&str], credentials: &str, root: &str, cache: &Cache) -> Result<Vec<String>, String> {
    let credentials = parse_credentials(credentials, "test")?;
    let (group, rest) = root.split_once(':').unwrap();
    let (artifact, version) = rest.split_once(':').unwrap();
    let module = Module { group: group.into(), artifact: artifact.into() };
    let coordinate = Coordinate { module, version: version.into() };
    let roots = vec![Root { coordinate, transitive: true }];
    let request = Request { roots, exclusions: Vec::new(), artifacts: Artifacts::default() };
    let repositories =
        urls.iter().map(|u| Repository::parse(u, &credentials)).collect::<Result<Vec<_>, _>>()?;
    let files = resolve(&repositories, cache, &request)?;
    Ok(files.iter().map(|f| f.strip_prefix(&cache.dir).unwrap().to_string_lossy().into_owned()).collect())
}

/// Returns a cache `name` in the build directory, emptied.
fn cache(name: &str) -> Cache {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&dir);
    Cache { dir, offline: false }
}

/// Returns the cache directory of the files of server `authority`, as user `user`.
fn cached(authority: &str, user: &str) -> String {
    format!("http/{user}{}", authority.replace(':', "%3A"))
}

#[test]
fn downloads_into_the_cache_and_reads_it_offline() {
    let server = serve(|_, _, _| None);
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
    let server = serve(move |path, _, _| (path == "q/d/1/d-1.jar.sha1").then(|| (200, wrong.to_vec())));
    let cache = cache("http-bad-sha1");
    let url = format!("http://{}", server.authority);
    assert!(fetch(&[&url], "q:t2:1", &cache).unwrap_err().contains("SHA-1 is"));
    assert!(!cache.dir.join(cached(&server.authority, "")).join("q/d/1/d-1.jar").exists());

    let server = serve(|path, _, _| path.ends_with(".sha1").then(|| (403, Vec::new())));
    let url = format!("http://{}", server.authority);
    assert_eq!(fetch(&[&url], "q:t2:1", &cache).unwrap().len(), 1);
}

#[test]
fn retries_busy_servers_and_passes_over_failing_repositories() {
    let busy = serve(|path, _, n| (path.ends_with(".jar") && n == 0).then(|| (503, Vec::new())));
    let cache = cache("http-retry");
    assert_eq!(fetch(&[&format!("http://{}", busy.authority)], "q:t2:1", &cache).unwrap().len(), 1);

    let refusing = serve(|_, _, _| Some((403, Vec::new())));
    let good = serve(|_, _, _| None);
    let urls = [format!("http://{}", refusing.authority), format!("http://{}", good.authority)];
    let files = fetch(&[&urls[0], &urls[1]], "q:t1:1", &cache).unwrap();
    assert!(files.iter().all(|f| f.starts_with(&cached(&good.authority, ""))));
}

#[test]
fn keeps_the_password_of_a_repository_url_out_of_paths_and_messages() {
    let server = serve(|path, auth, _| match auth {
        _ if path.contains("t2") => Some((500, Vec::new())),
        "Basic YWxpY2U6czNjcmV0" => None,
        _ => Some((401, Vec::new())),
    });
    let cache = cache("http-password");
    let url = format!("http://alice:s3cret@{}", server.authority);
    let files = fetch(&[&url], "q:d:1", &cache).unwrap();
    assert_eq!(files, [format!("{}/q/d/1/d-1.jar", cached(&server.authority, "alice%40"))]);
    let error = fetch(&[&url], "q:t2:1", &cache).unwrap_err();
    assert!(error.contains("HTTP status 500") && !error.contains("s3cret"), "{error}");
}

#[test]
fn sends_credentials_by_host_and_realm_as_coursier() {
    let server = serve(|_, auth, _| (auth != "Basic YWxpY2U6czNjcmV0").then(|| (401, Vec::new())));
    let url = format!("http://{}", server.authority);
    let cache = cache("http-credentials");

    let error = fetch(&[&url], "q:d:1", &cache).unwrap_err();
    assert!(error.contains(&format!("for host 127.0.0.1 (realm \"{REALM}\"); set are []")), "{error}");
    let error = fetch_with(&[&url], "127.0.0.1 alice:wrong", "q:d:1", &cache).unwrap_err();
    assert!(error.contains("refuses the credentials of user alice"), "{error}");
    let error = fetch_with(&[&url], "127.0.0.1(Other) alice:s3cret", "q:d:1", &cache).unwrap_err();
    assert!(error.contains("set are [127.0.0.1(Other) alice:****]") && !error.contains("s3cret"), "{error}");

    let realm = format!("127.0.0.1({REALM}) alice:s3cret");
    let after_challenge = fetch_with(&[&url], &realm, "q:d:1", &cache).unwrap();
    assert_eq!(after_challenge, [format!("{}/q/d/1/d-1.jar", cached(&server.authority, ""))]);
    let right_away = fetch_with(&[&url], "other bob:x\n127.0.0.1 alice:s3cret", "q:d:1", &cache).unwrap();
    assert_eq!(right_away, [format!("{}/q/d/1/d-1.jar", cached(&server.authority, "alice%40"))]);
}

#[test]
fn keeps_credentials_on_a_redirect_to_the_same_host() {
    let server = serve(|path, auth, _| match path.strip_prefix("moved/") {
        Some(rest) => Some((302, format!("/{rest}").into_bytes())),
        None => (auth != "Basic YWxpY2U6czNjcmV0").then(|| (401, Vec::new())),
    });
    let url = format!("http://{}/moved", server.authority);
    let cache = cache("http-redirect");
    let files = fetch_with(&[&url], "127.0.0.1 alice:s3cret", "q:d:1", &cache).unwrap();
    assert_eq!(files, [format!("{}/moved/q/d/1/d-1.jar", cached(&server.authority, "alice%40"))]);
}

#[test]
fn refuses_ivy_repositories_missing_directories_and_remote_snapshots() {
    assert!(matches!(Repository::parse("central", &[]), Ok(Repository::Remote(_))));
    assert!(Repository::parse("ivy2Local", &[]).is_err_and(|e| e.contains("Ivy")));
    assert!(Repository::parse("no/such/dir", &[]).is_err_and(|e| e.contains("no such directory")));
    let server = serve(|_, _, _| None);
    let cache = cache("http-snapshot");
    let error = fetch(&[&format!("http://{}", server.authority)], "q:d:1-SNAPSHOT", &cache).unwrap_err();
    assert!(error.contains("-SNAPSHOT versions"), "{error}");
}
