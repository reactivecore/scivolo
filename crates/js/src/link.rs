//! Links a program's Scala.js IR into JavaScript with the Scala.js linker `scala-js-ld`.

use crate::Output;
use sjsir::MemberNamespace;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The file name of the linker, in the distribution's `lib/` and in its fetched directory.
pub const LINKER: &str = "scala-js-ld";

/// The IR name of the method a program starts with.
const MAIN_METHOD: &str = "main;[Ljava.lang.String;V";

/// The directory in the output directory the linker writes to.
const LINK_DIR: &str = ".scala-js-ld";

/// The file the linked program is written to.
const MAIN_JS: &str = "main.js";

/// How the linker optimizes the program.
#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Mode {
    /// Optimized by the Scala.js optimizer (sbt's `fastLinkJS`).
    Fast,
    /// Also minified by the Closure Compiler (sbt's `fullLinkJS`).
    Full,
}

/// Links the IR in directory `out` with the Scala.js libraries and the jars or directories `cp`
/// into `out/main.js`, which runs the `main` method of class `main` (scala-cli's `ScalaJsLinker`
/// with `--noStdlib`, `-mm` and `--fastOpt` or `--fullOpt`). The linker checks the IR first.
/// Refuses when the linker or a library is missing (there is no `scala-js-ld` for Linux arm64)
/// or the linker fails.
pub fn link(out: &Path, cp: &[PathBuf], main: &str, mode: Mode) -> Result<(), String> {
    let ld = linker()?;
    let jars = [libs::scala_js_jars()?, cp.to_vec()].concat();
    let opt = match mode {
        Mode::Fast => "--fastOpt",
        Mode::Full => "--fullOpt",
    };
    let dir = out.join(LINK_DIR);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;

    let status = Command::new(&ld)
        .args(["-q", "--checkIR", "--noStdlib", opt, "-z"])
        .arg(&dir)
        .args(["-mm", &format!("{main}.main")])
        .arg(out)
        .args(&jars)
        .status()
        .map_err(|e| format!("running {}: {e}", ld.display()))?;
    if !status.success() {
        return Err(format!("{LINKER} failed ({status})"));
    }

    std::fs::rename(dir.join(MAIN_JS), out.join(MAIN_JS)).map_err(|e| format!("moving {MAIN_JS}: {e}"))?;
    std::fs::remove_dir_all(&dir).map_err(|e| format!("removing {}: {e}", dir.display()))
}

/// Locates the linker: in the distribution's `lib/`, else where `just fetch-scala-js-ld` puts it.
pub fn linker() -> Result<PathBuf, String> {
    let fetched = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tmp/tools")
        .join(format!("{LINKER}-{}", libs::SCALA_JS))
        .join(LINKER);
    let ld = dist::file(LINKER, fetched);
    match ld.exists() {
        true => Ok(ld),
        false => Err(format!("no {LINKER} at {} (none exists for Linux arm64)", ld.display())),
    }
}

/// Determines the class whose `main` method a program of `files` starts with: `chosen` if given,
/// else the one class with a static `main(Array[String])`; refuses none or several.
pub fn main_class(files: &[Output], chosen: Option<&str>) -> Result<String, String> {
    if let Some(c) = chosen {
        return Ok(c.to_owned());
    }
    let mut mains = Vec::new();
    for f in files.iter().filter(|f| f.path.ends_with(".sjsir")) {
        let class = sjsir::deserialize(&f.bytes).map_err(|e| format!("reading {}: {e:?}", f.path))?;
        let is_main = |m: &sjsir::MethodDef| {
            m.flags.namespace() == Some(MemberNamespace::PublicStatic) && m.name.name.display() == MAIN_METHOD
        };
        if class.methods.iter().any(is_main) {
            mains.push(class.name.name.as_str().to_owned());
        }
    }
    match <[String; 1]>::try_from(mains) {
        Ok([main]) => Ok(main),
        Err(mains) if mains.is_empty() => Err("no main method to link (`--main-class`)".to_owned()),
        Err(mains) => {
            Err(format!("several main classes: {}; choose one with `--main-class`", mains.join(", ")))
        }
    }
}
