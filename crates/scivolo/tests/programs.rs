//! Runs every program in `tests/programs/<name>/` (its NIR, entry point `<name>`) and compares
//! the output with `<name>.check`, which the Scala Native build of the same program printed;
//! cold, from a heap snapshot, tiered up at once and without inlining.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What `scivolo` reports when the Scala Native libraries are missing.
const MISSING_LIBRARIES: &str = "or the Coursier cache";

/// When the VM lowers a method again with its callees inlined.
#[derive(Clone, Copy)]
enum Mode {
    Default,
    TierUpAtOnce,
    NoInline,
}

fn command(cp: &[&Path], main: &str, snapshot: Option<&Path>) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo"));
    for dir in cp {
        command.arg("--cp").arg(dir);
    }
    command.arg(main);
    match snapshot {
        Some(file) => command.env("SCIVOLO_SNAPSHOT", file),
        None => command.env("SCIVOLO_NO_SNAPSHOT", "1"),
    };
    command
}

fn run(dir: &Path, main: &str, snapshot: Option<&Path>, mode: Mode) -> Result<String, String> {
    let mut command = command(&[dir], main, snapshot);
    match mode {
        Mode::Default => &mut command,
        Mode::TierUpAtOnce => command.env("SCIVOLO_TIER_UP", "1"),
        Mode::NoInline => command.env("SCIVOLO_NO_INLINE", "1"),
    };
    let out = command.output().map_err(|e| e.to_string())?;
    match out.status.success() {
        true => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        false => Err(String::from_utf8_lossy(&out.stderr).into_owned()),
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/programs")
}

fn run_all(snapshot: Option<&Path>, mode: Mode) {
    let dirs: Vec<PathBuf> =
        std::fs::read_dir(root()).unwrap().map(|e| e.unwrap().path()).filter(|d| d.is_dir()).collect();
    let failures = Mutex::new(Vec::new());
    in_parallel(&dirs, |dir| {
        if let Some(failure) = failure(dir, snapshot, mode) {
            failures.lock().unwrap().push(failure);
        }
    });

    let mut failures = failures.into_inner().unwrap();
    failures.sort();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Runs the program in `dir`; returns how its output differs from its `.check`, if it does.
/// Outside CI, skips the program when the Scala Native libraries are missing.
fn failure(dir: &Path, snapshot: Option<&Path>, mode: Mode) -> Option<String> {
    let name = dir.file_name().unwrap().to_str().unwrap();
    let expected = std::fs::read_to_string(dir.join(format!("{name}.check"))).unwrap();
    match run(dir, name, snapshot, mode) {
        Ok(out) if out == expected => None,
        Ok(out) => Some(format!("{name}: expected\n{expected}\ngot\n{out}")),
        Err(e) if e.contains(MISSING_LIBRARIES) && std::env::var_os("CI").is_none() => {
            eprintln!("{name} skipped: Scala Native libraries are not in the Coursier cache");
            None
        }
        Err(e) => Some(format!("{name}: {e}")),
    }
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

#[test]
fn programs() {
    run_all(None, Mode::Default);
}

#[test]
fn programs_tiered_up_at_once() {
    run_all(None, Mode::TierUpAtOnce);
}

#[test]
fn programs_without_inlining() {
    run_all(None, Mode::NoInline);
}

#[test]
fn programs_from_a_snapshot() {
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("programs-snapshot.bin");
    let _ = std::fs::remove_file(&file);
    let hello = root().join("hello");
    if run(&hello, "hello", Some(&file), Mode::Default).is_err_and(|e| e.contains(MISSING_LIBRARIES)) {
        return;
    }
    let traced = |cp: &[&Path]| {
        let out = command(cp, "hello", Some(&file)).env("SCIVOLO_TRACE", "1").output().unwrap();
        (String::from_utf8_lossy(&out.stderr).into_owned(), String::from_utf8_lossy(&out.stdout).into_owned())
    };
    assert!(traced(&[&hello]).0.contains("snapshot restored"));
    let shadowing = Path::new(env!("CARGO_TARGET_TMPDIR")).join("shadowing");
    std::fs::create_dir_all(shadowing.join("java/lang")).unwrap();
    std::fs::write(shadowing.join("java/lang/Shadowing.nir"), b"").unwrap();
    let (trace, out) = traced(&[&hello, &shadowing]);
    assert!(trace.contains("snapshot not used") && out == "Hello, world!\n", "{trace}");
    std::fs::remove_file(&file).unwrap();
    let (trace, _) = traced(&[&hello, &shadowing]);
    assert!(trace.contains("no snapshot") && !file.exists(), "{trace}");
    run(&hello, "hello", Some(&file), Mode::Default).unwrap();
    run_all(Some(&file), Mode::Default);
}

#[test]
fn restored_snapshot_reads_the_environment_anew() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("environment-snapshot");
    std::fs::create_dir_all(&dir).unwrap();
    let (source, file) = (dir.join("tmpdir.scala"), dir.join("snapshot.bin"));
    std::fs::write(&source, "@main def tmpdir(): Unit = println(System.getProperty(\"java.io.tmpdir\"))\n")
        .unwrap();
    let _ = std::fs::remove_file(&file);
    let run = |tmp: &str| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_scivolo"));
        command.arg(&source).env("SCIVOLO_SNAPSHOT", &file).env("SCIVOLO_TRACE", "1").env("TMPDIR", tmp);
        let out = command.output().unwrap();
        (String::from_utf8_lossy(&out.stderr).into_owned(), String::from_utf8_lossy(&out.stdout).into_owned())
    };
    let (trace, out) = run("/first");
    if trace.contains(MISSING_LIBRARIES) {
        return;
    }
    assert_eq!(out, "/first\n", "{trace}");
    let (trace, out) = run("/second");
    assert!(trace.contains("snapshot restored") && out == "/second\n", "{trace}{out}");
}

/// A program that collects until a cleared weak reference reaches its queue.
const WEAK_QUEUE: &str = "import java.lang.ref.{ReferenceQueue, WeakReference}
def weak(q: ReferenceQueue[AnyRef]): WeakReference[AnyRef] = new WeakReference(new Array[Int](10), q)
@main def weakqueue(): Unit =
  val q = new ReferenceQueue[AnyRef]
  val refs = List.fill(100)(weak(q))
  var junk: List[Array[Int]] = Nil
  var rounds = 0
  while rounds < 50 && q.poll() == null do
    junk = List.fill(1000)(new Array[Int](1000))
    System.gc()
    rounds += 1
  println(s\"enqueued ${rounds < 50} ${refs.size}\")
";

#[test]
fn cleared_weak_references_are_enqueued() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("weak-queue");
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("weakqueue.scala");
    std::fs::write(&source, WEAK_QUEUE).unwrap();
    let out =
        Command::new(env!("CARGO_BIN_EXE_scivolo")).arg(&source).env("SCIVOLO_NO_SNAPSHOT", "1").output();
    let out = out.unwrap();
    let (stderr, stdout) = (String::from_utf8_lossy(&out.stderr), String::from_utf8_lossy(&out.stdout));
    if stderr.contains(MISSING_LIBRARIES) {
        return;
    }
    assert_eq!(stdout, "enqueued true 100\n", "{stderr}");
}

#[test]
fn unloadable_reflective_class_of_a_dependency_is_skipped() {
    let dep = Path::new(env!("CARGO_TARGET_TMPDIR")).join("unloadable-dep");
    let _ = std::fs::remove_dir_all(&dep);
    std::fs::create_dir_all(&dep).unwrap();
    let loadable =
        ["Plugin.nir", "Single.nir", "Single$.nir", "Single$$scalanative$ReflectivelyInstantiate$.nir"];
    let unloadable = ["Plain.nir", "Plain$scalanative$ReflectivelyInstantiate$.nir"];
    for file in loadable.into_iter().chain(unloadable) {
        std::fs::copy(root().join("reflectiveinstantiation").join(file), dep.join(file)).unwrap();
    }
    let hello = root().join("hello");
    let out = command(&[&hello, &dep], "hello", None).output().unwrap();
    let (stderr, stdout) = (String::from_utf8_lossy(&out.stderr), String::from_utf8_lossy(&out.stdout));
    if stderr.contains(MISSING_LIBRARIES) {
        return;
    }
    assert_eq!(stdout, "Hello, world!\n", "{stderr}");
}

#[test]
fn corrupt_cache_snapshot_is_replaced() {
    let cache = Path::new(env!("CARGO_TARGET_TMPDIR")).join("corrupt-cache");
    let _ = std::fs::remove_dir_all(&cache);
    let hello = root().join("hello");
    let traced = || {
        let mut command = command(&[&hello], "hello", None);
        command.env_remove("SCIVOLO_NO_SNAPSHOT").env("SCIVOLO_CACHE", &cache).env("SCIVOLO_TRACE", "1");
        String::from_utf8_lossy(&command.output().unwrap().stderr).into_owned()
    };
    if traced().contains(MISSING_LIBRARIES) {
        return;
    }
    let mut files = std::fs::read_dir(&cache).unwrap().map(|e| e.unwrap().path());
    let snap = files.find(|p| p.file_name().unwrap().to_string_lossy().starts_with("snap-")).unwrap();
    std::fs::write(&snap, b"corrupt").unwrap();
    assert!(traced().contains("snapshot not used"));
    assert!(traced().contains("snapshot restored"));
}
