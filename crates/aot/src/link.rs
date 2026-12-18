//! Links the object with its variadic call shims, the C stub, the runtime helpers, Scala
//! Native's C runtime and the program's C libraries through `cc`.

use crate::codegen::Compiled;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// The C libraries every executable is linked with.
const FIXED: &[&str] = if cfg!(target_os = "macos") { &["z"] } else { &["z", "pthread", "m"] };

/// The directories searched for libraries besides the linker's own, as Scala Native's
/// `Discover.linkingOptions`.
const LIBRARY_DIRS: [&str; 3] = ["/usr/local/lib", "/opt/local/lib", "/opt/homebrew/lib"];

/// `output` with `suffix` appended to its file name.
fn beside(output: &Path, suffix: &str) -> PathBuf {
    let mut path = output.as_os_str().to_owned();
    path.push(suffix);
    PathBuf::from(path)
}

/// The C compiler, optimizing and keeping frame pointers for the stack walk of `c/trace.c`.
fn cc() -> Command {
    let mut cmd = Command::new(std::env::var("CC").unwrap_or_else(|_| "cc".into()));
    cmd.args(["-O2", "-fno-omit-frame-pointer"]);
    cmd
}

fn run(cmd: &mut Command, what: &str) -> Result<(), String> {
    let status = cmd.status().map_err(|e| format!("{what}: {e}"))?;
    match status.success() {
        true => Ok(()),
        false => Err(format!("{what} failed")),
    }
}

/// The result of `cmd` with its error output.
fn captured(cmd: &mut Command) -> Result<Output, String> {
    cmd.stdout(Stdio::inherit()).output().map_err(|e| format!("cc: {e}"))
}

/// The `-L`s of the `LIBRARY_DIRS` that exist.
fn library_dirs() -> impl Iterator<Item = String> {
    LIBRARY_DIRS.iter().filter(|d| Path::new(d).is_dir()).map(|d| format!("-L{d}"))
}

/// The `-l`s of the libraries `names`, on Linux as a group, in which static libraries may need
/// each other in any order.
fn library_args(names: &[&str]) -> Vec<String> {
    let mut args: Vec<String> = names.iter().map(|name| format!("-l{name}")).collect();
    if !cfg!(target_os = "macos") && !args.is_empty() {
        args.insert(0, "-Wl,--start-group".into());
        args.push("-Wl,--end-group".into());
    }
    args
}

/// The error for the first of `libraries` that `cc` cannot link with `options`; none if it links
/// all or `options` fail by themselves. Links an empty shared library at `probe` with each.
fn unlinkable(options: &[String], libraries: &BTreeMap<String, String>, probe: &Path) -> Option<String> {
    let links = |name: &str| {
        let mut cmd = cc();
        cmd.args(options).arg("-shared").arg("-o").arg(probe).arg(format!("-l{name}"));
        captured(&mut cmd).is_ok_and(|out| out.status.success())
    };
    let found = links("c").then(|| libraries.iter().find(|(name, _)| !links(name)));
    let _ = std::fs::remove_file(probe);
    let (name, asking) = found??;
    Some(format!(
        "cannot link library `{name}` (@link(\"{name}\") of {asking}); if it is not found, give its \
         directory with --native-linking -L<dir> or `//> using nativeLinking -L<dir>`"
    ))
}

/// Links `program` with the C stub `stub` (`main.c` or `entry.c`), the collector settings of
/// `gc_defines` (`GcOptions::defines`), the C runtime that has its object header and the
/// libraries its `@link`s name into `output`, passing `options` to `cc`. Fails naming the first
/// library `cc` cannot link, if it is one, with the linker's output.
pub fn executable(
    program: &Compiled,
    options: &[String],
    stub: &str,
    gc_defines: &[String],
    output: &Path,
) -> Result<(), String> {
    if let Some(dir) = output.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let (obj, src, shim_obj) =
        (beside(output, ".scivolo-aot.o"), beside(output, ".scivolo-aot.c"), beside(output, ".shims.o"));
    std::fs::write(&obj, &program.object).map_err(|e| format!("{}: {e}", obj.display()))?;
    std::fs::write(&src, &program.shims).map_err(|e| format!("{}: {e}", src.display()))?;
    let c = dist::file("aot/c", Path::new(env!("CARGO_MANIFEST_DIR")).join("c"));
    let shimmed = run(cc().args(["-w", "-c", "-o"]).arg(&shim_obj).arg(&src), "cc (shims)");

    let mut options = options.to_vec();
    let named: Vec<&str> =
        program.libraries.keys().map(String::as_str).filter(|name| !FIXED.contains(name)).collect();
    if !named.is_empty() {
        options.extend(library_dirs());
    }
    let mut cmd = cc();
    let multithreading = program.header.has_lock_word();
    cmd.args(program.header.c_options()).args(gc_defines).arg("-o").arg(output).arg(&obj).arg(&shim_obj);
    let runtime =
        [stub, "gc_config.c", "rt.c", "natives.c", "stack.c", "trace.c", "resources.c", "c_unwind.c"];
    let threads = ["threads.c", "thread_life.c", "managed_scope.c", "module_wait.c"]
        .into_iter()
        .filter(|_| multithreading);
    for file in runtime.into_iter().chain(threads) {
        cmd.arg(c.join(file));
    }
    cmd.arg(snrt::archive(multithreading)).args(&options).args(library_args(&named));
    cmd.args(FIXED.iter().map(|name| format!("-l{name}")));
    let linked = shimmed.and_then(|()| captured(&mut cmd));
    for file in [&obj, &src, &shim_obj] {
        let _ = std::fs::remove_file(file);
    }

    let linked = linked?;
    let messages = String::from_utf8_lossy(&linked.stderr);
    if !linked.status.success()
        && let Some(error) = unlinkable(&options, &program.libraries, &beside(output, ".probe"))
    {
        return Err(format!("{error}\n{}", messages.trim_end()));
    }
    eprint!("{messages}");
    linked.status.success().then_some(()).ok_or_else(|| "cc failed".into())
}
