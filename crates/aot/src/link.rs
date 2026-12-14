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

/// The C compiler, keeping frame pointers for the stack walk of `c/trace.c`.
fn cc() -> Command {
    let mut cmd = Command::new(std::env::var("CC").unwrap_or_else(|_| "cc".into()));
    cmd.arg("-fno-omit-frame-pointer");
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

/// `options`, then a `-L` for each of `LIBRARY_DIRS` that exists.
fn with_library_dirs(options: &[String]) -> Vec<String> {
    let dirs = LIBRARY_DIRS.iter().filter(|d| Path::new(d).is_dir());
    options.iter().cloned().chain(dirs.map(|d| format!("-L{d}"))).collect()
}

/// The error for the first of `libraries` that `cc` does not find with `options`; none if all
/// are found or `options` fail by themselves. Links an empty shared library at `probe` with each.
fn missing(options: &[String], libraries: &BTreeMap<String, String>, probe: &Path) -> Option<String> {
    let links = |name: &str| {
        let mut cmd = cc();
        cmd.args(options).arg("-shared").arg("-o").arg(probe).arg(format!("-l{name}"));
        captured(&mut cmd).is_ok_and(|out| out.status.success())
    };
    let found = links("c").then(|| libraries.iter().find(|(name, _)| !links(name)));
    let _ = std::fs::remove_file(probe);
    let (name, asking) = found??;
    Some(format!(
        "library `{name}` not found (@link(\"{name}\") of {asking}); give its directory with \
         --native-linking -L<dir> or `//> using nativeLinking -L<dir>`"
    ))
}

/// Links `program` with the C stub `stub` (`main.c` or `entry.c`) and the libraries its `@link`s
/// name into `output`, passing `options` to `cc`. Fails naming the first library `cc` does not
/// find, else with the linker's output on stderr.
pub fn executable(program: &Compiled, options: &[String], stub: &str, output: &Path) -> Result<(), String> {
    if let Some(dir) = output.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let (obj, src, shim_obj) =
        (beside(output, ".scivolo-aot.o"), beside(output, ".scivolo-aot.c"), beside(output, ".shims.o"));
    std::fs::write(&obj, &program.object).map_err(|e| format!("{}: {e}", obj.display()))?;
    std::fs::write(&src, &program.shims).map_err(|e| format!("{}: {e}", src.display()))?;
    let c = dist::file("aot/c", Path::new(env!("CARGO_MANIFEST_DIR")).join("c"));
    let shimmed = run(cc().args(["-w", "-c", "-o"]).arg(&shim_obj).arg(&src), "cc (shims)");

    let options = with_library_dirs(options);
    let named = program.libraries.keys().map(String::as_str).filter(|name| !FIXED.contains(name));
    let mut cmd = cc();
    cmd.arg("-o").arg(output).arg(&obj).arg(&shim_obj);
    for file in [stub, "rt.c", "natives.c", "stack.c", "trace.c", "resources.c"] {
        cmd.arg(c.join(file));
    }
    cmd.arg(snrt::archive()).args(&options);
    cmd.args(FIXED.iter().copied().chain(named).map(|name| format!("-l{name}")));
    let linked = shimmed.and_then(|()| captured(&mut cmd));
    for file in [&obj, &src, &shim_obj] {
        let _ = std::fs::remove_file(file);
    }

    let linked = linked?;
    let not_found = match linked.status.success() {
        true => None,
        false => missing(&options, &program.libraries, &beside(output, ".probe")),
    };
    if let Some(error) = not_found {
        return Err(error);
    }
    eprint!("{}", String::from_utf8_lossy(&linked.stderr));
    linked.status.success().then_some(()).ok_or_else(|| "cc failed".into())
}
