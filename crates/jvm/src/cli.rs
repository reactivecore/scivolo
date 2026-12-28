//! The command line of scivolo-jvm.

use clap::{Args, Parser};
use std::path::PathBuf;
use std::time::Instant;

/// Compiles Scala files through the Rust frontend into JVM class files and TASTy files; the
/// files are typed as one unit, with the options of their `//> using options` directives. Java
/// files among them are parsed for their declarations, which the Scala files see, and compiled by
/// javac after them, if there is one, into the output directory or jar. When the frontend refuses
/// a file, the refused files are reported, nothing is written and the run fails.
///
/// Environment: SCIVOLO_LIBS holds the library jars (default: the distribution's, else the
/// Coursier cache).
#[derive(Parser)]
#[command(name = "scivolo-jvm", version = version::VERSION)]
pub struct Cli {
    /// A jar or directory of TASTy and Java class files the sources see; left out if it does not
    /// exist, as dotty leaves out a missing class path entry.
    #[arg(long)]
    pub cp: Vec<PathBuf>,
    #[command(flatten)]
    pub libraries: libs::deps::DepOptions,
    /// A jar or directory of NIR files compiled before; macro calls run in a VM over the library's NIR,
    /// these, and the NIR lowered from the TASTy of the `--cp` jars for classes these lack.
    #[arg(long)]
    pub macro_cp: Vec<PathBuf>,
    /// The directory to write the class files to, or a jar if it ends in `.jar`.
    #[arg(short)]
    pub d: PathBuf,
    /// The jar manifest's `Main-Class` (dotty's `-Xmain-class`).
    #[arg(long)]
    pub main_class: Option<String>,
    /// The sources are Scala's library's, typed without its jar; or part of it, the rest in the
    /// first `--cp` jar, compiled in the same run. Against the JDK 17 API as its build's
    /// `-java-output-version 17`.
    #[arg(long)]
    pub scalalib: bool,
    /// A compiler option of all sources, checked as the options of their directives.
    #[arg(long = "scalac-option", allow_hyphen_values = true)]
    pub scalac_options: Vec<String>,
    /// Leaves the Java files to javac run afterwards by the caller, as sbt's Zinc does.
    #[arg(long)]
    pub no_javac: bool,
    /// Writes the classes, main classes and problems of the run to this file for a build tool
    /// (`report.rs` describes its records).
    #[arg(long)]
    pub report: Option<PathBuf>,
    /// Writes into the report what sbt's Zinc knows of each class that is not local: its names,
    /// the API test discovery reads, its dependencies and the names it uses.
    #[arg(long)]
    pub zinc_api: bool,
    /// Writes only the TASTy files, as dotty's `-Yearly-tasty-output` with `-Ystop-before:erasure`;
    /// Java files are not compiled.
    #[arg(long, conflicts_with_all = ["zinc_api", "report", "main_class"])]
    pub tasty_only: bool,
    /// Writes the classes of the files the frontend accepts, leaving out the refused ones and the
    /// files that need them, then fails; for measurements only.
    #[arg(long)]
    pub leave_out_refused: bool,
    /// Prints what the Scala 2 pickles of the `--cp` jars enter and refuse instead of compiling;
    /// for measurements only.
    #[arg(long)]
    pub scala2_report: bool,
    #[command(flatten)]
    pub timings: TimingOutputs,
    /// The number of threads of the run; the output is the same for any number (ADR 0147).
    /// Default: `-Ybackend-parallelism`'s, else 1.
    #[arg(long, value_parser = clap::value_parser!(u16).range(1..))]
    pub threads: Option<u16>,
    /// Experimental: the number of processes of the run, each writing the output of a group of
    /// the files; one when the output is a jar or Java files are compiled. With more than one,
    /// TASTy UUIDs and Zinc's name hashes depend on the groups (ADR 0158). Default: 1.
    #[arg(long, value_parser = clap::value_parser!(u16).range(1..))]
    pub processes: Option<u16>,
    /// The group `K/N` of the files whose output this process writes, of a run over N processes.
    #[arg(long, value_parser = syntax::config::FileGroup::parse, hide = true)]
    pub file_group: Option<syntax::config::FileGroup>,
    /// The Scala and Java files.
    #[arg(required_unless_present = "scala2_report")]
    pub files: Vec<String>,
    #[command(flatten)]
    pub quirks: lower::QuirkSwitches,
}

/// The options that tell where the time of a run goes; a run refused as a whole tells nothing.
#[derive(Args)]
pub struct TimingOutputs {
    /// Prints the wall time of each stage of the run to stderr, in seconds.
    #[arg(long = "timings")]
    pub print: bool,
    /// Writes the timings as JSON to this file: the stages, and the self time of each phase per
    /// source file and class, with counters (`Timings::json` describes it); of one process only.
    #[arg(long = "timings-json", value_name = "FILE", conflicts_with = "processes")]
    pub json: Option<PathBuf>,
}

impl TimingOutputs {
    /// Reads the clock if the run is to be profiled, for `Universe::start_profile`.
    pub fn profile_start(&self) -> Option<Instant> {
        self.json.as_ref().map(|_| Instant::now())
    }
}
