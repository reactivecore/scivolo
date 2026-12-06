//! Links a program's Scala.js IR into JavaScript with the Scala.js linker `scala-js-ld`.

mod outputs;

use crate::Output;
use sjsir::MemberNamespace;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The file name of the linker, in the distribution's `lib/` and in its fetched directory.
pub const LINKER: &str = "scala-js-ld";

/// The directory of the fetched tools, from this crate's directory.
const FETCHED_DIR: &str = "../../tmp/tools";

/// The IR name of the method a program starts with.
const MAIN_METHOD: &str = "main;[Ljava.lang.String;V";

/// The directory in the output directory the linker writes to.
const LINK_DIR: &str = ".scala-js-ld";

/// How the linker optimizes the program.
#[derive(Clone, Copy, clap::ValueEnum)]
pub enum Mode {
    /// Optimized by the Scala.js optimizer (sbt's `fastLinkJS`).
    Fast,
    /// Also minified by the Closure Compiler (sbt's `fullLinkJS`).
    Full,
}

/// The kind of JavaScript module the linker writes (Scala.js's `ModuleKind`).
#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ModuleKind {
    /// A script: top-level exports become global variables, `@JSImport` takes its global fallback.
    #[value(name = "NoModule", alias = "nomodule")]
    NoModule,
    /// A CommonJS module, `require`d from node.
    #[value(name = "CommonJSModule", alias = "commonjs")]
    CommonJs,
    /// An ECMAScript module, written to `main.mjs`, which node runs as such.
    #[value(name = "ESModule", alias = "esmodule")]
    EsModule,
}

impl ModuleKind {
    /// Names the kind as `scala-js-ld`'s `--moduleKind` takes it.
    fn linker_name(self) -> &'static str {
        match self {
            ModuleKind::NoModule => "NoModule",
            ModuleKind::CommonJs => "CommonJSModule",
            ModuleKind::EsModule => "ESModule",
        }
    }

    /// Names the extension of the file of the linked module.
    fn extension(self) -> &'static str {
        match self {
            ModuleKind::EsModule => "mjs",
            ModuleKind::NoModule | ModuleKind::CommonJs => "js",
        }
    }
}

/// Links the IR in directory `out` with the Scala.js libraries and the jars or directories `cp`
/// into `out/main.js` (`main.mjs` for an ES module; none when only other modules have code), and
/// the module of each other `moduleID` of a top-level export beside it, of
/// module kind `kind`, which runs the `main` method of class `main` on loading,
/// if given (scala-cli's `ScalaJsLinker` with `--noStdlib`, `--moduleKind`, `-mm` and `--fastOpt`
/// or `--fullOpt`). The linker checks the IR first. The files of an earlier link into `out` are
/// removed. Refuses when the linker or a library is missing (there is no `scala-js-ld` for Linux
/// arm64), the linker fails, or a linked file would overwrite another file of `out`.
pub fn link(
    out: &Path,
    cp: &[PathBuf],
    main: Option<&str>,
    mode: Mode,
    kind: ModuleKind,
) -> Result<(), String> {
    let ld = linker()?;
    let jars = [libs::scala_js_jars()?, cp.to_vec()].concat();
    let opt = match mode {
        Mode::Fast => "--fastOpt",
        Mode::Full => "--fullOpt",
    };
    let dir = out.join(LINK_DIR);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;

    let mut command = Command::new(&ld);
    command.args(["-q", "--checkIR", "--noStdlib", opt, "-z"]).arg(&dir);
    command.args([
        "--moduleKind",
        kind.linker_name(),
        "--jsFilePattern",
        &format!("%s.{}", kind.extension()),
    ]);
    if let Some(main) = main {
        command.args(["-mm", &format!("{main}.main")]);
    }
    let status =
        command.arg(out).args(&jars).status().map_err(|e| format!("running {}: {e}", ld.display()))?;
    if !status.success() {
        return Err(format!("{LINKER} failed ({status})"));
    }

    let moved = outputs::move_into(&dir, out);
    std::fs::remove_dir_all(&dir).map_err(|e| format!("removing {}: {e}", dir.display()))?;
    moved
}

/// Locates the linker: in the distribution's `lib/`, else where `just fetch-scala-js-ld` puts it.
pub fn linker() -> Result<PathBuf, String> {
    let ld = dist::file(LINKER, fetched_linker());
    match ld.exists() {
        true => Ok(ld),
        false => Err(format!("no {LINKER} at {} (none exists for Linux arm64)", ld.display())),
    }
}

/// Determines the path `just fetch-scala-js-ld` puts the linker at.
fn fetched_linker() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(FETCHED_DIR)
        .join(format!("{LINKER}-{}", libs::SCALA_JS))
        .join(LINKER)
}

/// Determines the class whose `main` method a program of `files` starts with: `chosen` if given,
/// else the one class with a static `main(Array[String])`, else none for a module (`kind` other
/// than `NoModule`) or a script with top-level exports, its global variables; refuses several,
/// and none for a script without exports.
pub fn main_class(
    files: &[Output],
    chosen: Option<&str>,
    kind: ModuleKind,
) -> Result<Option<String>, String> {
    if let Some(c) = chosen {
        return Ok(Some(c.to_owned()));
    }
    let (mut mains, mut exports) = (Vec::new(), false);
    for f in files.iter().filter(|f| f.path.ends_with(".sjsir")) {
        let class = sjsir::deserialize(&f.bytes).map_err(|e| format!("reading {}: {e:?}", f.path))?;
        let is_main = |m: &sjsir::MethodDef| {
            m.flags.namespace() == Some(MemberNamespace::PublicStatic) && m.name.name.display() == MAIN_METHOD
        };
        if class.methods.iter().any(is_main) {
            mains.push(class.name.name.as_str().to_owned());
        }
        exports |= !class.top_level_export_defs.is_empty();
    }
    match <[String; 1]>::try_from(mains) {
        Ok([main]) => Ok(Some(main)),
        Err(mains) if mains.is_empty() && (exports || kind != ModuleKind::NoModule) => Ok(None),
        Err(mains) if mains.is_empty() => {
            Err("no main method to link (`--main-class`, or `--module-kind` for a module)".to_owned())
        }
        Err(mains) => {
            Err(format!("several main classes: {}; choose one with `--main-class`", mains.join(", ")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linker_is_looked_up_where_the_fetch_script_puts_it() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script =
            std::fs::read_to_string(root.join("scripts/fetch-scala-js-ld.sh")).expect("the fetch script");
        let ld = fetched_linker();
        let dir = ld.parent().and_then(Path::file_name).and_then(|d| d.to_str()).expect("a directory name");
        assert_eq!(dir, format!("{LINKER}-{}", libs::SCALA_JS));
        assert!(
            script.contains(&format!("/tmp/tools/{LINKER}-$UPSTREAM_SCALAJS\n")),
            "fetch-scala-js-ld.sh puts no linker in {dir}"
        );
        assert!(
            script.contains("/download/v$UPSTREAM_SCALAJS/"),
            "fetch-scala-js-ld.sh fetches another version"
        );
        assert!(
            script.contains(&format!("bin=$dir/{LINKER}\n")),
            "fetch-scala-js-ld.sh names the linker otherwise"
        );
    }
}
