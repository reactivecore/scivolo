//! Programs of `tests/aot` using libraries run as scripts, compiled by the own frontend with
//! their `//> using dep` dependencies from scivolo-fetch; skipped outside CI when it cannot
//! provide them.

mod run_limit;

use run_limit::RUN_TIMEOUT_SECS;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Checks the output of program `name` run as a script; with `as_flags`, its dependencies are
/// passed as `--dep` and its directives blanked.
fn check_script(name: &str, as_flags: bool) {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/aot").join(name);
    let Some(out) = run_script(name, as_flags, &[]) else { return };
    let expected = std::fs::read_to_string(src.join(format!("{name}.check"))).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{}", String::from_utf8_lossy(&out.stderr));
}

/// Runs program `name` as `check_script` does, with `options` before it; `None` outside CI when
/// scivolo-fetch cannot provide its dependencies.
fn run_script(name: &str, as_flags: bool, options: &[&str]) -> Option<std::process::Output> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/aot").join(name);
    let program = std::fs::read_to_string(src.join(format!("{name}.scala"))).unwrap();
    let deps: Vec<String> = program
        .lines()
        .filter_map(|l| l.strip_prefix("//> using dep "))
        .map(|d| d.trim().to_owned())
        .collect();
    let mut wanted = libs::deps::Libraries::default();
    wanted.add(&deps, &[], Path::new(""));
    let code: Vec<&str> =
        program.lines().map(|l| if as_flags && l.starts_with("//>") { "" } else { l }).collect();
    if let Err(e) = libs::jars()
        .and_then(|_| libs::deps::fetch(&wanted, libs::deps::Platform::Native).map_err(|e| e.to_string()))
        && std::env::var_os("CI").is_none()
    {
        eprintln!("skipped: {e}");
        return None;
    }
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("libraries").join(name);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{name}.scala"));
    std::fs::write(&file, code.iter().map(|l| format!("{l}\n")).collect::<String>()).unwrap();
    let cache = dir.join("cache");
    let _ = std::fs::remove_dir_all(cache.join("scripts"));
    let images = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("images");
    libimage::cache::share_images(&images, &cache);
    let flags = deps.iter().filter(|_| as_flags).flat_map(|d| ["--dep", d]);
    let out = Command::new(env!("CARGO_BIN_EXE_scivolo"))
        .env("SCIVOLO_TIMEOUT", RUN_TIMEOUT_SECS)
        .env("SCIVOLO_CACHE", &cache)
        .args(flags)
        .args(options)
        .arg(&file)
        .output()
        .unwrap();
    libimage::cache::share_images(&cache, &images);
    Some(out)
}

#[cfg(unix)]
#[test]
fn reads_a_repository_directory_relative_to_the_script() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("libraries/relative");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fetch/tests/repo").canonicalize().unwrap();
    std::os::unix::fs::symlink(repo, dir.join("scripts/repo")).unwrap();
    let script = "//> using repository repo\n//> using dep q:t1:1\n@main def relative() = println(\"ok\")\n";
    std::fs::write(dir.join("scripts/relative.scala"), script).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_scivolo"))
        .current_dir(&dir)
        .env("SCIVOLO_CACHE", dir.join("cache"))
        .arg("scripts/relative.scala")
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    if stderr.contains("scivolo-fetch not found") && std::env::var_os("CI").is_none() {
        eprintln!("skipped: {stderr}");
        return;
    }
    assert!(stderr.contains("scripts/repo/q/d/2/d-2.jar holds no NIR"), "{stderr}");
}

#[test]
fn izumi_reflect_tag_with_its_quirk() {
    check_script("izumi", false);
    let Some(off) = run_script("izumi", false, &["--no-quirk", "izumi-reflect"]) else { return };
    let stderr = String::from_utf8_lossy(&off.stderr);
    assert!(stderr.contains("no method java.lang.Class::D10getMethods"), "{stderr}");
}

#[test]
fn circe_codec_derives_in_a_script() {
    check_script("circe", true);
}

#[test]
fn ujson_runs_in_a_script() {
    check_script("ujson", false);
}

#[test]
fn upickle_derives_in_a_script() {
    check_script("Lh24upickle", false);
}

#[test]
fn pprint_runs_in_a_script() {
    check_script("pprint", false);
    check_script("Lh24pprint", false);
}

#[test]
fn oslib_runs_in_a_script() {
    check_script("oslib", false);
    check_script("osproc", false);
    check_script("Lh24oslib", false);
}

#[test]
fn fastparse_macros_expand_in_a_script() {
    check_script("fastparse", false);
    check_script("fastparsews", false);
}

#[test]
fn mainargs_macros_expand_in_a_script() {
    check_script("mainargs", false);
}

#[test]
fn scala_natives_test_interface_comes_with_munit_and_by_itself() {
    check_script("testinterface", false);
    check_script("sbtdefs", true);
}

#[test]
fn sourcecode_macros_expand_in_a_script() {
    check_script("sourcecode", false);
}
