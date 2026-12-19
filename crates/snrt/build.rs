//! Compiles Scala Native's C runtime sources from `native/` into one shared library and two
//! static archives, the second with Scala Native's multithreading.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "c") {
            out.push(path);
        }
    }
}

fn check(cmd: &mut Command, what: &str) {
    let status = cmd.status().unwrap_or_else(|e| panic!("running {what}: {e}"));
    assert!(status.success(), "{what} failed");
}

/// The C compiler with the options of one build of the runtime, and where its objects go.
struct Build<'a> {
    cc: &'a str,
    native: &'a Path,
    obj_dir: PathBuf,
    options: &'a [&'a str],
}

impl Build<'_> {
    /// Compiles each of `files` into an object of its own, `NUM_JOBS` at a time.
    fn objects(&self, files: &[PathBuf]) -> Vec<PathBuf> {
        std::fs::create_dir_all(&self.obj_dir).expect("creating the object directory");
        let jobs = std::env::var("NUM_JOBS")
            .ok()
            .and_then(|n| n.parse().ok())
            .or_else(|| std::thread::available_parallelism().ok().map(|n| n.get()))
            .unwrap_or(4)
            .max(1);
        let objs: Vec<PathBuf> = files.iter().enumerate().map(|(i, f)| self.object_name(i, f)).collect();
        let mut failed = Vec::new();
        for chunk in files.iter().zip(&objs).collect::<Vec<_>>().chunks(jobs) {
            let children: Vec<_> = chunk.iter().map(|(file, obj)| (self.compile(file, obj), obj)).collect();
            for (mut child, obj) in children {
                let ok = child.wait().is_ok_and(|s| s.success());
                if !ok {
                    failed.push(obj.display().to_string());
                }
            }
        }
        assert!(failed.is_empty(), "compiling {} failed", failed.join(", "));
        objs
    }

    /// `obj_dir/<index>_<path under native with _ for />.o`.
    fn object_name(&self, index: usize, file: &Path) -> PathBuf {
        let rel = file.strip_prefix(self.native).expect("source under native/");
        let name = format!("{index}_{}", rel.to_string_lossy().replace('/', "_"));
        self.obj_dir.join(name).with_extension("o")
    }

    fn compile(&self, file: &Path, obj: &Path) -> std::process::Child {
        let mut cmd = Command::new(self.cc);
        if file.extension().is_some_and(|e| e == "c") {
            cmd.arg("-std=gnu11");
        }
        cmd.args(["-O2", "-fPIC", "-w", "-c", "-DNDEBUG"])
            .args(["-DSCALANATIVE_COMPILE_ALWAYS", "-D__SCALANATIVE_JAVALIB_Z", "-DSCALANATIVE_GC_IMMIX"])
            .args(GC_CONFIG)
            .arg("-include")
            .arg(self.native.join(GC_CONFIG_HEADER))
            .args(self.options)
            .arg("-I")
            .arg(self.native.join("nativelib/scala-native"))
            .arg("-I")
            .arg(self.native.join("nativelib/scala-native/gc"))
            .arg(file)
            .arg("-o")
            .arg(obj)
            .stdin(Stdio::null())
            .spawn()
            .expect("running the C compiler")
    }
}

/// The collector settings Scala Native's `GarbageCollectorConfig` passes by default, but those of
/// `GC_CONFIG_HEADER`.
const GC_CONFIG: [&str; 4] = [
    "-DSCALANATIVE_GC_CONFIG_SYNC_TIMEOUT_MS=60000ULL",
    "-DSCALANATIVE_GC_CONFIG_SYNC_WARNING_INTERVAL_MS=10000ULL",
    "-DSCALANATIVE_GC_CONFIG_LOG_LEVEL=GC_LOG_LEVEL_WARN",
    "-DSCALANATIVE_GC_CONFIG_STATS_ENABLED=0",
];

/// The header under `native/` included in every source: the collector settings an executable may
/// set (heap sizes and ratios), taken from functions.
const GC_CONFIG_HEADER: &str = "scivolo/gc_config.h";

/// The option that builds the runtime with several mutator threads and a lock word in objects;
/// threads stop for the collector where they poll, not by a trap.
const MULTITHREADING: &str = "-DSCALANATIVE_MULTITHREADING_ENABLED";

/// The C sources under `native/` only the multithreaded archive has: the entry of threads C
/// created into Scala code, the module initialization of several threads, and one-shot
/// continuations.
const MULTITHREADING_ONLY: [&str; 4] = [
    "nativelib/scala-native/delimcc_oneshot.c",
    "nativelib/scala-native/externalThreads.c",
    "nativelib/scala-native/gc/immix_commix/ExternalThreads.c",
    "nativelib/scala-native/module_load.c",
];

/// The assembly sources under `native/` of the multithreaded archive: the entry of a new
/// continuation stack.
const MULTITHREADING_ASSEMBLY: [&str; 1] = ["nativelib/scala-native/delimcc/switch.S"];

/// Archives `objs` at `archive`.
fn archive(objs: &[PathBuf], archive: &Path) {
    let _ = std::fs::remove_file(archive);
    let ar = std::env::var("AR").unwrap_or_else(|_| "ar".into());
    check(Command::new(ar).arg("crs").arg(archive).args(objs), "archiving the Scala Native C runtime");
}

fn main() {
    let native = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../native");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR"));
    let mut files = Vec::new();
    sources(&native, &mut files);
    files.sort();
    let cc = std::env::var("CC").unwrap_or_else(|_| "clang".into());
    let build = |dir: &str, options: &[&str], files: &[PathBuf]| {
        Build { cc: &cc, native: &native, obj_dir: out_dir.join(dir), options }.objects(files)
    };
    let single_threaded: Vec<PathBuf> =
        files.iter().filter(|f| !MULTITHREADING_ONLY.iter().any(|m| f.ends_with(m))).cloned().collect();

    let objs = build("obj", &[], &single_threaded);
    let lib = out_dir.join(if cfg!(target_os = "macos") { "libsnrt.dylib" } else { "libsnrt.so" });
    let mut cmd = Command::new(&cc);
    cmd.args(["-shared"]).args(&objs).arg("-lz").arg("-o").arg(&lib);
    if cfg!(target_os = "macos") {
        cmd.args(["-undefined", "dynamic_lookup"]);
    } else {
        cmd.arg("-lpthread");
    }
    check(&mut cmd, "linking the Scala Native C runtime");

    let (single, multi) = (out_dir.join("libsnrt.a"), out_dir.join("libsnrt-mt.a"));
    archive(&objs, &single);
    files.extend(MULTITHREADING_ASSEMBLY.iter().map(|f| native.join(f)));
    archive(&build("obj-mt", &[MULTITHREADING], &files), &multi);

    println!("cargo:rerun-if-changed={}", native.display());
    println!("cargo:rustc-env=SNRT_PATH={}", lib.display());
    println!("cargo:rustc-env=SNRT_ARCHIVE={}", single.display());
    println!("cargo:rustc-env=SNRT_ARCHIVE_MT={}", multi.display());
}
