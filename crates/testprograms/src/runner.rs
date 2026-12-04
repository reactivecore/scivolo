use crate::wrap::package;
use std::path::{Path, PathBuf};

/// The object of a program's extra source whose `main` runs the program through the runner.
const PROGRAM_RUN: &str = "ProgramRun";

/// The object of the generated main that runs programs one after another.
pub const RUNNER_MAIN: &str = "scivolo.programs.Main";

/// Locates the runner (`Runner.scala`) the `ProgramRun` of each program calls.
pub fn runner_source() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("Runner.scala")
}

/// Writes the extra source of program `name` that runs it through the runner: its `ProgramRun`,
/// whose `main` evaluates `call` in the program's package, e.g. `Test.main(Array())`. An
/// `experimental` one is marked `@experimental`, so that it may call experimental code but no
/// source may refer to it.
pub fn program_run(name: &str, call: &str, experimental: bool) -> String {
    let mark = if experimental { "@scala.annotation.experimental " } else { "" };
    format!(
        "package {}\n\n{mark}object {PROGRAM_RUN}:\n  def main(args: Array[String]): Unit =\n    \
         scivolo.programs.Runner.run(\"{name}\", () => {call})\n",
        package(name)
    )
}

/// Names the `main` method of the `ProgramRun` of program `name`, as linkers take it.
pub fn program_run_main(name: &str) -> String {
    format!("{}.{PROGRAM_RUN}.main", package(name))
}

/// Writes the source of `RUNNER_MAIN`, whose `main` calls the `ProgramRun` of each of `names`.
pub fn runner_main(names: &[&str]) -> String {
    let (package, object) = RUNNER_MAIN.rsplit_once('.').expect("a qualified name");
    let calls: String = names.iter().map(|n| format!("    {}(args)\n", program_run_main(n))).collect();
    format!("package {package}\n\nobject {object}:\n  def main(args: Array[String]): Unit =\n{calls}")
}
