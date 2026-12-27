//! The lowering of one TASTy or Java class file of the sources, each in a universe of its own.

use crate::{Compiled, FromTasty, MacroCalls};
use classfile::{Jdk, SharedJdk};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::{MutexGuard, PoisonError};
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
    /// What declares the classes the jars lack.
    declared: Declared,
    /// The top-level names the TASTy file lowered last refers to that its universe lacks.
    pub unresolved: Vec<String>,
}

/// What declares the classes macro bodies may name that the library lacks.
#[derive(Clone, Default)]
pub struct Declared {
    /// The JDK whose class files declare the JDK classes the library lacks
    /// (`java.time.Duration`), which have no NIR.
    pub jdk: Option<SharedJdk>,
    /// The quirks switched on: `enumeratum` declares the members of dotty's compiler it answers.
    pub quirks: vm::Quirks,
    /// The directories of TASTy files that declare the classes of the run's suspended files,
    /// which have no NIR yet.
    pub outlines: Vec<PathBuf>,
}

impl TastyFiles {
    /// Creates the lowering of the files of `sources`, read in universes over `library` (Scala
    /// Native's view of the libraries), `sources` and the outlines of `declared`, with what
    /// `declared` declares; a JDK that is not readable declares nothing.
    pub fn new(library: &[PathBuf], sources: &[PathBuf], mut declared: Declared) -> TastyFiles {
        let jars = [library, sources, &declared.outlines].concat();
        declared.jdk = declared.jdk.filter(|jdk| locked(jdk).is_readable());
        TastyFiles { jars, library_jars: library.len(), java_jars: None, declared, unresolved: Vec::new() }
    }

    /// The jars of the universes, the library's then the sources.
    pub fn jars(&self) -> &[PathBuf] {
        &self.jars
    }

    /// Runs `read` on the JDK of the universes, if they have one.
    pub fn with_jdk<R>(&self, read: impl FnOnce(&mut Jdk) -> R) -> Option<R> {
        Some(read(&mut locked(self.declared.jdk.as_ref()?)))
    }

    /// Tells whether the universes declare the members the `enumeratum` quirk answers.
    pub fn declares_enumeratum(&self) -> bool {
        self.declared.quirks.has(vm::Quirk::Enumeratum)
    }

    /// Lowers the TASTy file of top-level name `tasty`, its macro calls handled as `calls` says,
    /// or its Java class file if `java`; why not, also for a library that cannot be read.
    pub fn compile(&mut self, tasty: &str, java: bool, calls: MacroCalls<'_>) -> Result<Compiled, String> {
        let enumeratum = self.declares_enumeratum();
        let (jars, library_jars, java_jars) = (&self.jars, self.library_jars, &mut self.java_jars);
        let jdk = &self.declared.jdk;
        let mut open = || {
            let mut u = Universe::open(jars).unwrap_or_else(|e| panic!("{e:?}"));
            if let Some(jdk) = jdk {
                u.set_lacking_jdk_classes(jdk.clone());
            }
            if enumeratum {
                super::enumeratum::declare(&mut u);
            }
            let counts = (library_jars, jars.len());
            let read = java_jars.get_or_insert_with(|| java_jars_of(&u, counts)).clone();
            u.use_java_classfiles(&read).unwrap_or_else(|e| panic!("{e:?}"));
            u
        };
        let unresolved = &mut self.unresolved;
        unresolved.clear();
        let compiled = catch_unwind(AssertUnwindSafe(|| {
            let mut from = FromTasty::new(&mut open);
            if java {
                return from.compile_java(tasty).map(Compiled::Files);
            }
            let compiled = from.compile_calling(tasty, calls);
            *unresolved = from.unresolved;
            compiled
        }));
        match compiled {
            Ok(compiled) => compiled.map_err(|refusal| refusal.what),
            Err(_) => Err(format!("an unreadable library ({tasty})")),
        }
    }
}

/// Locks `jdk`, also after a panic of a holder.
fn locked(jdk: &SharedJdk) -> MutexGuard<'_, Jdk> {
    jdk.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The jars of universe `u` over `jars` jars whose Java class files a universe of Scala Native's
/// view reads: those of the library, its first `library_jars` jars, with Scala Native's API, and
/// the sources.
fn java_jars_of(u: &Universe, (library_jars, jars): (usize, usize)) -> Vec<usize> {
    let native = |i: usize| u.tasty_paths(i).iter().any(|p| p.starts_with(SCALA_NATIVE_DIR));
    (0..library_jars).filter(|&i| native(i)).chain(library_jars..jars).collect()
}
