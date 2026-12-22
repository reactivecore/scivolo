//! The command line of scivolo-js.

use clap::Parser;
use jsgen::link::{Mode, ModuleKind};
use std::path::PathBuf;

/// Compiles Scala files through the Rust frontend for Scala.js: a Scala.js IR file (`.sjsir`), a
/// JVM class file and the TASTy of each class, as dotty `-scalajs` does. The files are typed as one
/// unit, with the options of their `//> using options` directives. When the frontend refuses a
/// file, the refused files are reported, nothing is written (but with `--leave-out-refused`) and
/// the run fails. Warnings are printed after the refusals; under `-Werror` or a `-Wconf` rule
/// making them errors they fail the run as well, refused where `-Wconf` rules are given. With
/// `--link`, the files are then linked with the bundled `scala-js-ld` into `main.js` beside them.
///
/// Environment: SCIVOLO_LIBS holds the library jars (default: the distribution's, else the
/// Coursier cache).
#[derive(Parser)]
#[command(name = "scivolo-js", version = version::VERSION)]
pub struct Cli {
    /// A jar or directory of TASTy and Java class files the sources see; `--link` links its
    /// Scala.js IR with them. Left out if it does not exist, as dotty leaves out a missing class
    /// path entry.
    #[arg(long)]
    pub cp: Vec<PathBuf>,
    #[command(flatten)]
    pub libraries: libs::deps::DepOptions,
    /// Types the sources against the `--cp` entries and the JDK's API only: the `--cp` entries
    /// are a build tool's dependency class path, which holds Scala's and Scala.js's libraries.
    #[arg(long)]
    pub dependency_classpath: bool,
    /// The directory to write the files to.
    #[arg(short)]
    pub d: PathBuf,
    /// Links the program into `<d>/main.js`, optimized (`fast`) or also minified (`full`).
    #[arg(long)]
    pub link: Option<Mode>,
    /// The kind of module `--link` writes (an ES module to `<d>/main.mjs`).
    #[arg(long, alias = "moduleKind", default_value = "NoModule")]
    pub module_kind: ModuleKind,
    /// The class whose `main` method the linked program runs (default: the one there is; a module
    /// needs none).
    #[arg(long)]
    pub main_class: Option<String>,
    /// A compiler option of all sources, checked as the options of their directives.
    #[arg(long = "scalac-option", allow_hyphen_values = true)]
    pub scalac_options: Vec<String>,
    /// Writes the classes, main classes and problems of the run to this file for a build tool,
    /// as scivolo-jvm does (`jvmgen::report` describes its records).
    #[arg(long)]
    pub report: Option<PathBuf>,
    /// Writes into the report what sbt's Zinc knows of each class that is not local: its names,
    /// the API test discovery reads, its dependencies and the names it uses.
    #[arg(long)]
    pub zinc_api: bool,
    /// Writes the files of the sources the frontend accepts, leaving out the refused ones and the
    /// files that need them, then fails; for tests and measurements only.
    #[arg(long)]
    pub leave_out_refused: bool,
    /// The number of threads of the run; the output is the same for any number (ADR 0147).
    /// Default: `-Ybackend-parallelism`'s, else 1.
    #[arg(long, value_parser = clap::value_parser!(u16).range(1..))]
    pub threads: Option<u16>,
    /// Experimental: the number of processes of the run, each writing the output of a group of
    /// the files; one when the run links. With more than one, TASTy UUIDs and Zinc's name hashes
    /// depend on the groups (ADR 0158). Default: 1.
    #[arg(long, value_parser = clap::value_parser!(u16).range(1..))]
    pub processes: Option<u16>,
    /// The group `K/N` of the files whose output this process writes, of a run over N processes.
    #[arg(long, value_parser = syntax::config::FileGroup::parse, hide = true)]
    pub file_group: Option<syntax::config::FileGroup>,
    /// The Scala files, and Java files whose declarations the Scala files see; as dotty, nothing
    /// is written for a Java file.
    #[arg(required = true)]
    pub files: Vec<String>,
    #[command(flatten)]
    pub quirks: lower::QuirkSwitches,
}
