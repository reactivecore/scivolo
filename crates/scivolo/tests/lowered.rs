//! The programs of `tests/programs` (but those `not-lowered.txt` leaves out), some of `tests/jvm` and
//! those of `tests/vm`, run as `scivolo FILE.scala` through the Rust frontend and lowering
//! (`SCIVOLO_FRONTEND=strict`); the output must equal `<name>.check`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The programs of `tests/jvm` that also run through the VM, those Scala Native fails to compile,
/// link or run as we do among them, each its name and main class.
const JVM_PROGRAMS: [(&str, &str); 14] = [
    ("staticassign", "Staticassign"),
    ("staticforwarders", "Staticforwarders"),
    ("inlinemirrors", "Inlinemirrors"),
    ("contextxxl", "Contextxxl"),
    ("boxedcasts", "Boxedcasts"),
    ("pkginit", "Pkginit"),
    ("hkarraynew", "Test"),
    ("keptliteralviews", "keptliteralviews"),
    ("extensiontupling", "extensiontupling"),
    ("nestedmismatchviews", "nestedmismatchviews"),
    ("unionargresults", "Unionargresults"),
    ("viewargretyped", "viewargretyped"),
    ("sambridgesgeneric", "sambridgesgeneric"),
    ("andqualaccessors", "andqualaccessors.Andqualaccessors"),
];

#[test]
fn lowered_programs_print_what_scala_native_prints() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/programs");
    let programs = discovered_programs(&dir);
    let programs: Vec<(&str, &str)> = programs.iter().map(|p| (p.as_str(), p.as_str())).collect();
    prints_the_checks(&dir, "lowered-cache", &programs);
}

/// Lists the programs in `dir` but those `not-lowered.txt` leaves out of `run`.
fn discovered_programs(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap());
    let mut programs: Vec<String> = entries
        .filter(|e| e.file_type().unwrap().is_dir())
        .map(|e| e.file_name().into_string().unwrap())
        .collect();
    let denied = std::fs::read_to_string(dir.join("not-lowered.txt")).unwrap();
    for line in denied.lines().filter(|l| !l.starts_with('#')) {
        let [check, program, _reason] =
            line.splitn(3, ' ').collect::<Vec<_>>().try_into().expect("a check, a program and a reason");
        assert!(programs.iter().any(|p| p == program), "not-lowered.txt: no program {program}");
        assert!(["run", "nir"].contains(&check), "not-lowered.txt: no check {check}");
        if check == "run" {
            programs.retain(|p| p != program);
        }
    }
    programs
}

#[test]
fn programs_scala_native_fails_on_print_what_the_jvm_prints() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    prints_the_checks(&root.join("tests/jvm"), "jvm-programs-cache", &JVM_PROGRAMS);
}

#[test]
fn allocations_in_a_safe_zone_go_to_the_zone() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    prints_the_checks(
        &root.join("tests/vm"),
        "vm-programs-cache",
        &[("safezone", "scala.scalanative.safezone")],
    );
}

/// Runs each of `programs`, its name and main class, from `dir`/`<name>/<name>.scala` and compares
/// its output with `<name>.check` beside it; the compiled scripts go to `cache`.
fn prints_the_checks(dir: &Path, cache: &str, programs: &[(&str, &str)]) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let libs = root.join("ref/libs");
    if !typer::dump::library_jars(&libs)[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let cache = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(cache);
    let _ = std::fs::remove_dir_all(cache.join("scripts"));
    let images = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("images");
    libimage::cache::share_images(&images, &cache);
    let failures = Mutex::new(Vec::new());
    in_parallel(programs, |&(program, main)| {
        let dir = dir.join(program);
        let run = Command::new(env!("CARGO_BIN_EXE_scivolo"))
            .env("SCIVOLO_LIBS", &libs)
            .env("SCIVOLO_CACHE", &cache)
            .env("SCIVOLO_FRONTEND", "strict")
            .env("SCIVOLO_SCALA_CLI", "no-scala-cli")
            .env("SCIVOLO_TIMEOUT", "60")
            .args(["--main", main])
            .arg(dir.join(format!("{program}.scala")))
            .output()
            .unwrap();
        let (stdout, stderr) = (String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
        let expected = std::fs::read_to_string(dir.join(format!("{program}.check"))).unwrap();
        let failure = match run.status.success() {
            true if stdout == expected => return,
            true => format!("{program}: expected\n{expected}\ngot\n{stdout}"),
            false => format!("{program}: {stderr}"),
        };
        failures.lock().unwrap().push(failure);
    });
    libimage::cache::share_images(&cache, &images);

    let failures = failures.into_inner().unwrap();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Runs `check` on each of `items`, on as many threads as there are cores.
fn in_parallel<T: Sync>(items: &[T], check: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(items.len());
    std::thread::scope(|s| {
        for _ in 0..threads {
            s.spawn(|| {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                    check(item);
                }
            });
        }
    });
}
