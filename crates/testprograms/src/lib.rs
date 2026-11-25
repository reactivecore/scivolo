//! Compiles the test programs of a backend as units, each program in a package of its own, and
//! reads what each printed when one process ran them all through a runner.

mod ended;
mod runner;
mod units;
mod wrap;

pub use ended::{Ended, compare, read_ended, run_all};
pub use runner::{RUNNER_MAIN, program_run, program_run_main, runner_main, runner_source};
pub use units::{Compile, compile_units};
pub use wrap::{PACKAGE_PREFIX, Source, Wrapped, package, scala_files, wrap};
