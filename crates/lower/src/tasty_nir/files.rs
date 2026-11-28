//! The lowering of one TASTy or Java class file of the sources, each in a universe of its own.

use crate::{Compiled, FromTasty, MacroCalls};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use tasty::Universe;
use tasty::defn::SCALA_NATIVE_DIR;

/// Lowers TASTy and Java class files of sources read in universes over a library and the
/// sources.
#[derive(Clone)]
pub struct TastyFiles {
    /// The jars of the universes the files are read in: the library's, then the sources.
    jars: Vec<PathBuf>,
    /// The number of library jars, before the sources in `jars`.
    library_jars: usize,
    /// The jars whose Java class files the universes read, found in the first universe.
    java_jars: Option<Vec<usize>>,
}

impl TastyFiles {
    /// Creates the lowering of the files of `sources`, read in universes over `library` (Scala
    /// Native's view of the libraries) and `sources`.
    pub fn new(library: &[PathBuf], sources: &[PathBuf]) -> TastyFiles {
        TastyFiles { jars: [library, sources].concat(), library_jars: library.len(), java_jars: None }
    }

    /// The jars of the universes, the library's then the sources.
    pub fn jars(&self) -> &[PathBuf] {
        &self.jars
    }

    /// Lowers the TASTy file of top-level name `tasty`, its macro calls handled as `calls` says,
    /// or its Java class file if `java`; why not, also for a library that cannot be read.
    pub fn compile(&mut self, tasty: &str, java: bool, calls: MacroCalls<'_>) -> Result<Compiled, String> {
        let (jars, library_jars, java_jars) = (&self.jars, self.library_jars, &mut self.java_jars);
        let mut open = || {
            let mut u = Universe::open(jars).unwrap_or_else(|e| panic!("{e:?}"));
            let counts = (library_jars, jars.len());
            let read = java_jars.get_or_insert_with(|| java_jars_of(&u, counts)).clone();
            u.use_java_classfiles(&read).unwrap_or_else(|e| panic!("{e:?}"));
            u
        };
        let compiled = catch_unwind(AssertUnwindSafe(|| {
            let mut from = FromTasty::new(&mut open);
            if java {
                from.compile_java(tasty).map(Compiled::Files)
            } else {
                from.compile_calling(tasty, calls)
            }
        }));
        match compiled {
            Ok(compiled) => compiled.map_err(|refusal| refusal.what),
            Err(_) => Err(format!("an unreadable library ({tasty})")),
        }
    }
}

/// The jars of universe `u` over `jars` jars whose Java class files a universe of Scala Native's
/// view reads: those of the library, its first `library_jars` jars, with Scala Native's API, and
/// the sources.
fn java_jars_of(u: &Universe, (library_jars, jars): (usize, usize)) -> Vec<usize> {
    let native = |i: usize| u.tasty_paths(i).iter().any(|p| p.starts_with(SCALA_NATIVE_DIR));
    (0..library_jars).filter(|&i| native(i)).chain(library_jars..jars).collect()
}
