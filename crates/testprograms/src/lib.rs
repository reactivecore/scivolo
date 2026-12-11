//! Compiles the test programs of a backend as units, each program in a package of its own, and
//! reads what each printed when one process ran them all through a runner; locates the library
//! jars of the tests and dotty's SemanticDB files of tests/semanticdb.

mod ended;
mod libs;
mod runner;
mod semanticdb;
mod units;
mod wrap;

pub use ended::{Ended, compare, read_ended, run_all};
pub use libs::{
    JAVALIB_TASTY, NATIVE_LIBRARY, SCALA_LIBRARY, library, libs_dir, present, repository, upstream,
};
pub use runner::{RUNNER_MAIN, program_run, program_run_main, runner_main, runner_source};
pub use semanticdb::{assert_dotty_semanticdb, semanticdb_sources};
pub use units::{Compile, compile_units};
pub use wrap::{PACKAGE_PREFIX, Source, Wrapped, package, scala_files, wrap};
