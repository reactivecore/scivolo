use crate::wrap::package;
use std::path::{Path, PathBuf};

/// The object of a program's extra source whose `main` runs the program through the runner.
pub const PROGRAM_RUN: &str = "ProgramRun";

/// Locates the runner (`Runner.scala`) the `ProgramRun` of each program calls.
pub fn runner_source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("Runner.scala")
}

/// Writes the extra source of program `name` whose object `main` has the `main` method: its
/// `ProgramRun`, which runs it through the runner.
pub fn program_run(name: &str, main: &str) -> String {
    format!(
        "package {}\n\nobject {PROGRAM_RUN}:\n  def main(args: Array[String]): Unit =\n    \
         scivolo.programs.Runner.run(\"{name}\", () => {main}.main(Array()))\n",
        package(name)
    )
}

/// Names the `main` method of the `ProgramRun` of program `name`, as linkers take it.
pub fn program_run_main(name: &str) -> String {
    format!("{}.{PROGRAM_RUN}.main", package(name))
}
