//! Libraries from Maven, fetched by `scivolo-fetch` with what they depend on.

mod platform;
mod program;

pub use platform::Platform;

use program::{fetch_command, output, run_fetch};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// Libraries from Maven a program asks for.
#[derive(Default)]
pub struct Libraries {
    /// The coordinates, as [`Platform::coordinate`] reads them.
    pub deps: Vec<String>,
    /// The repositories, after Maven Central or those `$SCIVOLO_FETCH_REPOSITORIES` lists, each
    /// once: URLs, absolute directories or names `scivolo-fetch` reads.
    pub repositories: Vec<String>,
}

impl Libraries {
    /// Adds coordinates `deps` and repositories `repositories`; a repository that names a
    /// directory relative to directory `base` is added as its absolute path, one already there
    /// not again.
    pub fn add(&mut self, deps: &[String], repositories: &[String], base: &Path) {
        self.deps.extend_from_slice(deps);
        for spec in repositories {
            let dir = base.join(spec);
            let spec = match std::path::absolute(&dir) {
                Ok(absolute) if !spec.contains("://") && dir.is_dir() => {
                    absolute.to_string_lossy().into_owned()
                }
                _ => spec.clone(),
            };
            if !self.repositories.contains(&spec) {
                self.repositories.push(spec);
            }
        }
    }

    /// Adds the libraries of `other`, whose directories are absolute.
    pub fn extend(&mut self, other: Libraries) {
        self.add(&other.deps, &other.repositories, Path::new(""));
    }
}

/// The command-line options that name libraries from Maven, those of every scivolo program.
#[derive(clap::Args, Default)]
pub struct DepOptions {
    /// A library from Maven, with what it depends on, fetched by scivolo-fetch onto the
    /// classpath: `group::artifact::version` or `group::artifact:version` (the artifact of this
    /// program's platform: `_native0.5_3` for scivolo and scivolo-aot, `_3` for scivolo-jvm,
    /// `_sjs1_3` for scivolo-js), or `group:artifact:version` as named; repeatable.
    #[arg(long = "dep", value_name = "COORDINATE")]
    pub deps: Vec<String>,
    /// A Maven repository libraries come from, after Maven Central, as scivolo-fetch's
    /// `--repository` takes it; repeatable.
    #[arg(long = "repository", value_name = "URL")]
    pub repositories: Vec<String>,
}

impl DepOptions {
    /// Returns the libraries the options name, a repository directory relative to the working
    /// directory.
    pub fn libraries(&self) -> Libraries {
        let mut libraries = Libraries::default();
        libraries.add(&self.deps, &self.repositories, Path::new(""));
        libraries
    }

    /// Returns the jars of the libraries the options name, built for `platform`, as [`fetch`]
    /// does.
    pub fn fetch(&self, platform: Platform) -> Result<Vec<PathBuf>, String> {
        fetch(&self.libraries(), platform)
    }
}

/// Returns the jars of `wanted`, built for `platform`, and of what they depend on, without the
/// Scala library and the platform's libraries the program links anyway: those listed before for
/// the same coordinates and repositories, if all are still there and none names a version range,
/// `latest` or a snapshot, else those `scivolo-fetch` fetches now.
pub fn fetch(wanted: &Libraries, platform: Platform) -> Result<Vec<PathBuf>, String> {
    let mut coordinates = coordinates(wanted, platform)?;
    coordinates.sort();
    coordinates.dedup();
    if coordinates.is_empty() {
        return Ok(Vec::new());
    }
    let repositories = &wanted.repositories;
    let mut h = DefaultHasher::new();
    (&coordinates, repositories, platform.fetch_options()).hash(&mut h);
    let list = crate::cache_dir().join("deps").join(format!("{:016x}", h.finish()));
    let fixed = !coordinates
        .iter()
        .any(|c| c.contains(['[', '(', ',', '+']) || c.contains("latest") || c.contains("SNAPSHOT"));
    if fixed && let Some(jars) = listed(&list) {
        return Ok(jars);
    }
    eprintln!("fetching {}", coordinates.join(" "));
    let out = run_fetch(&coordinates, repositories, platform)?;
    if !out.status.success() {
        return Err(format!("could not fetch {}", coordinates.join(" ")));
    }
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let jars: Vec<PathBuf> = text.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
    if let Some((extension, ir)) = platform.marker() {
        for jar in jars.iter().filter(|j| !holds(j, extension)) {
            eprintln!(
                "warning: {} holds no {ir}; only libraries built for this platform link",
                jar.display()
            );
        }
    }
    let _ =
        std::fs::create_dir_all(list.parent().unwrap_or(&list)).and_then(|()| std::fs::write(&list, text));
    Ok(jars)
}

/// The coordinates of `wanted` for `platform`, or the first malformed one.
fn coordinates(wanted: &Libraries, platform: Platform) -> Result<Vec<String>, String> {
    wanted.deps.iter().map(|d| platform.coordinate(d)).collect()
}

/// The jars listed in file `list`, if it exists and they all do.
fn listed(list: &Path) -> Option<Vec<PathBuf>> {
    let text = std::fs::read_to_string(list).ok()?;
    let jars: Vec<PathBuf> = text.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
    jars.iter().all(|j| j.exists()).then_some(jars)
}

/// Determines whether the jars of `wanted`, built for `platform`, are all in scivolo's cache.
/// Refuses malformed coordinates and a `scivolo-fetch` that cannot run.
pub fn in_cache(wanted: &Libraries, platform: Platform) -> Result<bool, String> {
    let mut command = fetch_command(&coordinates(wanted, platform)?, &wanted.repositories, platform);
    Ok(output(command.arg("--offline").stderr(Stdio::null()))?.status.success())
}

/// Whether `jar` holds a file with extension `extension`, by the names in its directory.
fn holds(jar: &Path, extension: &str) -> bool {
    std::fs::read(jar).is_ok_and(|bytes| bytes.windows(extension.len()).any(|w| w == extension.as_bytes()))
}
