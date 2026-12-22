//! Runs `scivolo-fetch`.

use super::Platform;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

/// The program that fetches libraries.
const FETCH: &str = "scivolo-fetch";

/// The variable that names the program that fetches libraries.
const FETCH_VAR: &str = "SCIVOLO_FETCH";

/// Builds the `scivolo-fetch` command for `coordinates` of `platform` with `repositories` after
/// the default ones.
pub fn fetch_command(coordinates: &[String], repositories: &[String], platform: Platform) -> Command {
    let mut command = Command::new(fetch_program());
    command.args(platform.fetch_options());
    command.args(repositories.iter().flat_map(|r| ["-r", r]));
    command.args(coordinates);
    command
}

/// Runs `scivolo-fetch` on `coordinates` of `platform` with `repositories` after the default
/// ones; its errors go to stderr.
pub fn run_fetch(
    coordinates: &[String],
    repositories: &[String],
    platform: Platform,
) -> Result<Output, String> {
    output(fetch_command(coordinates, repositories, platform).stderr(Stdio::inherit()))
}

/// Runs `command`, a `scivolo-fetch`, and returns its output; refuses one that cannot run.
pub fn output(command: &mut Command) -> Result<Output, String> {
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
