//! Scala Native libraries from Maven, fetched by `scivolo-fetch` with what they depend on.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// The program that fetches libraries.
const FETCH: &str = "scivolo-fetch";

/// The variable that names the program that fetches libraries.
const FETCH_VAR: &str = "SCIVOLO_FETCH";

/// The Scala Native libraries never fetched besides those of the library image: scala3lib, which
/// its scalalib replaces, and windowslib, which only Windows links.
const NOT_FETCHED: [&str; 2] = ["scala3lib", "windowslib"];

/// The Scala versions of the Scala Native libraries a Scala 3 library may depend on.
const SCALA_BINARIES: [&str; 2] = ["3", "2.13"];

/// Returns the `scivolo-fetch` options that leave out the Scala library and the Scala Native
/// libraries the library image holds.
fn platform_options() -> Vec<String> {
    let libs = super::LIBS.iter().chain(&NOT_FETCHED);
    let excluded =
        libs.flat_map(|lib| SCALA_BINARIES.map(|b| format!("org.scala-native:{lib}_native0.5_{b}")));
    let excluded = std::iter::once("org.scala-lang:*".to_owned()).chain(excluded);
    excluded.flat_map(|e| ["--exclude".to_owned(), e]).collect()
}

/// The Maven coordinate of `dep`: `g::a::v` and `g::a:v` name the Scala Native library
/// `g:a_native0.5_3:v`; `g:a:v` stays. A comma stands only inside a version range; parameters
/// such as `,exclude=…` are refused.
pub fn coordinate(dep: &str) -> Result<String, String> {
    let parts: Vec<&str> = dep.split(':').collect();
    let range = |v: &str| v.starts_with(['[', '(']) && v.ends_with([']', ')']);
    let named = |ps: &[&str]| {
        ps.iter().all(|p| !p.is_empty() && !p.contains(['=', '%']) && (!p.contains(',') || range(p)))
    };
    match parts[..] {
        [g, "", a, "", v] | [g, "", a, v] if named(&[g, a, v]) => Ok(format!("{g}:{a}_native0.5_3:{v}")),
        [g, a, v] if named(&[g, a, v]) => Ok(dep.to_owned()),
        _ => Err(format!(
            "{dep}: expected group::artifact::version, group::artifact:version or group:artifact:version"
        )),
    }
}

/// Libraries from Maven a program asks for.
#[derive(Default)]
pub struct Libraries {
    /// The coordinates, as [`coordinate`] reads them.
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

/// Returns the jars of `wanted` and of what they depend on, without the Scala library and the
/// Scala Native libraries of the library image: those listed before for the same coordinates and
/// repositories, if all are still there and none names a version range, `latest` or a snapshot,
/// else those `scivolo-fetch` fetches now.
pub fn fetch(wanted: &Libraries) -> Result<Vec<PathBuf>, String> {
    let mut coordinates = wanted.deps.iter().map(|d| coordinate(d)).collect::<Result<Vec<_>, _>>()?;
    coordinates.sort();
    coordinates.dedup();
    if coordinates.is_empty() {
        return Ok(Vec::new());
    }
    let repositories = &wanted.repositories;
    let mut h = DefaultHasher::new();
    (&coordinates, repositories, platform_options()).hash(&mut h);
    let list = crate::cache_dir().join("deps").join(format!("{:016x}", h.finish()));
    let fixed = !coordinates
        .iter()
        .any(|c| c.contains(['[', '(', ',', '+']) || c.contains("latest") || c.contains("SNAPSHOT"));
    if fixed && let Some(jars) = listed(&list) {
        return Ok(jars);
    }
    eprintln!("fetching {}", coordinates.join(" "));
    let out = run_fetch(&coordinates, repositories)?;
    if !out.status.success() {
        return Err(format!("could not fetch {}", coordinates.join(" ")));
    }
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let jars: Vec<PathBuf> = text.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
    for jar in jars.iter().filter(|j| !has_nir(j)) {
        eprintln!("warning: {} holds no NIR; only Scala Native libraries link", jar.display());
    }
    let _ =
        std::fs::create_dir_all(list.parent().unwrap_or(&list)).and_then(|()| std::fs::write(&list, text));
    Ok(jars)
}

/// The jars listed in file `list`, if it exists and they all do.
fn listed(list: &Path) -> Option<Vec<PathBuf>> {
    let text = std::fs::read_to_string(list).ok()?;
    let jars: Vec<PathBuf> = text.lines().filter(|l| !l.is_empty()).map(PathBuf::from).collect();
    jars.iter().all(|j| j.exists()).then_some(jars)
}

/// Determines whether the jars of `wanted` are all in scivolo's cache. Refuses malformed
/// coordinates and a `scivolo-fetch` that cannot run.
pub fn in_cache(wanted: &Libraries) -> Result<bool, String> {
    let coordinates = wanted.deps.iter().map(|d| coordinate(d)).collect::<Result<Vec<_>, _>>()?;
    let mut command = fetch_command(&coordinates, &wanted.repositories);
    Ok(output(command.arg("--offline").stderr(Stdio::null()))?.status.success())
}

/// Builds the `scivolo-fetch` command for `coordinates` with `repositories` after the default ones.
fn fetch_command(coordinates: &[String], repositories: &[String]) -> Command {
    let mut command = Command::new(fetch_program());
    command.args(platform_options());
    command.args(repositories.iter().flat_map(|r| ["-r", r]));
    command.args(coordinates);
    command
}

/// Runs `scivolo-fetch` on `coordinates` with `repositories` after the default ones; its errors
/// go to stderr.
fn run_fetch(coordinates: &[String], repositories: &[String]) -> Result<Output, String> {
    output(fetch_command(coordinates, repositories).stderr(Stdio::inherit()))
}

/// Runs `command`, a `scivolo-fetch`, and returns its output; refuses one that cannot run.
fn output(command: &mut Command) -> Result<Output, String> {
    let program = command.get_program().to_string_lossy().into_owned();
    command.output().map_err(|e| match e.kind() {
        ErrorKind::NotFound if std::env::var_os(FETCH_VAR).is_some() => {
            format!("{program} (${FETCH_VAR}): not found")
        }
        ErrorKind::NotFound => {
            format!("{FETCH} not found beside this program or on PATH; set {FETCH_VAR} to its path")
        }
        _ => format!("{program}: {e}"),
    })
}

/// Locates `scivolo-fetch`: `$SCIVOLO_FETCH`, else in the directory of the running program or
/// the one above it, else on PATH.
fn fetch_program() -> PathBuf {
    if let Some(program) = std::env::var_os(FETCH_VAR) {
        return PathBuf::from(program);
    }
    let name = format!("{FETCH}{}", std::env::consts::EXE_SUFFIX);
    let exe = std::env::current_exe().and_then(|e| e.canonicalize()).ok();
    let dirs = exe.iter().flat_map(|e| e.ancestors().skip(1).take(2));
    dirs.map(|d| d.join(&name)).find(|p| p.is_file()).unwrap_or_else(|| PathBuf::from(FETCH))
}

/// Whether `jar` holds a `.nir` file, by the names in its directory.
fn has_nir(jar: &Path) -> bool {
    std::fs::read(jar).is_ok_and(|bytes| bytes.windows(4).any(|w| w == b".nir"))
}

#[cfg(test)]
mod tests {
    use super::coordinate;

    #[test]
    fn scala_coordinates_name_native_artifacts() {
        let native = Ok("com.lihaoyi:geny_native0.5_3:1.1.0".to_owned());
        assert_eq!(coordinate("com.lihaoyi::geny::1.1.0"), native);
        assert_eq!(coordinate("com.lihaoyi::geny:1.1.0"), native);
        assert_eq!(coordinate("org.x:y:1"), Ok("org.x:y:1".into()));
        assert!(coordinate("geny").is_err() && coordinate("a::b").is_err() && coordinate("a::b:").is_err());
        assert_eq!(coordinate("a:b:[1.0,2.0)"), Ok("a:b:[1.0,2.0)".into()));
        assert!(coordinate("a::b:1,").is_err() && coordinate("a::b:1,intransitive").is_err());
        assert!(coordinate("a::b:1,exclude=c%d").is_err() && coordinate("a:b,url=x:1").is_err());
    }
}
