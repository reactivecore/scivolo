//! The macro VM's provider of the NIR files a library ships only as TASTy (ADR 0130, ADR 0149).

mod cache;
mod defining_files;
mod enumeratum;
mod files;
mod source;

pub use cache::SOURCE as CACHE_SOURCE;
pub use files::{Declared, TastyFiles};

use crate::{Compiled, MacroCalls, NirFile};
use cache::Cached;
use defining_files::tasty_names;
use rustc_hash::{FxHashMap, FxHashSet};
use source::Source;
use std::path::PathBuf;

/// Lowers the TASTy files of jars and class directories to the NIR files a VM misses, a jar's
/// through the cache, each file once per process. A file with a macro call or macro annotation
/// is deferred until the driver supplies it (ADR 0149).
pub struct TastyNir {
    /// The lowering of the files.
    files: TastyFiles,
    /// The entries of the jars whose TASTy files are lowered, opened on the first miss.
    sources: Option<Vec<Source>>,
    /// The paths of the sources among the jars.
    source_paths: Vec<PathBuf>,
    /// NIR files lowered and not yet asked for, by top-level name.
    lowered: FxHashMap<String, Vec<u8>>,
    /// The TASTy files lowered, refused or deferred, by top-level name.
    done: FxHashSet<String>,
    /// The deferred TASTy files not supplied yet, by top-level name, with their sources.
    deferred: Vec<(String, usize)>,
    /// Why TASTy files were refused, by top-level name.
    refused: FxHashMap<String, String>,
    /// The refusals not yet taken.
    refusals: Vec<String>,
    /// The TASTy files lowered or refused that refer to top-level names their universe lacks, each
    /// with those names.
    unresolved: Vec<(String, Vec<String>)>,
}

impl TastyNir {
    /// Creates the provider of the NIR files of the TASTy files of `sources`, read in universes
    /// over `library` (Scala Native's view of the libraries) and `sources`, with what `declared`
    /// declares. A lookup of a JDK class it declares is refused: it has no NIR.
    pub fn new(library: &[PathBuf], sources: &[PathBuf], declared: Declared) -> TastyNir {
        TastyNir {
            files: TastyFiles::new(library, sources, declared),
            sources: None,
            source_paths: sources.iter().filter(|p| p.exists()).cloned().collect(),
            lowered: FxHashMap::default(),
            done: FxHashSet::default(),
            deferred: Vec::new(),
            refused: FxHashMap::default(),
            refusals: Vec::new(),
            unresolved: Vec::new(),
        }
    }

    /// Lowers or reads from the cache the TASTy file `tasty` of the source `at`, or its Java class
    /// file if `java`; records why not, or the file as deferred if it has a macro call.
    fn lower(&mut self, at: usize, tasty: &str, java: bool) {
        let Some(source) = self.sources.as_ref().and_then(|s| s.get(at)) else { return };
        let (state, unresolved) = match source.cache() {
            Some(cache) => (cache.state(tasty), cache.unresolved(tasty)),
            None => (Cached::Absent, Vec::new()),
        };
        match state {
            Cached::Lowered => self.note_unresolved(tasty, unresolved),
            Cached::Refused(why) => {
                self.note_unresolved(tasty, unresolved);
                self.refuse(tasty, why);
            }
            Cached::Absent => {
                let compiled = self.files.compile(tasty, java, MacroCalls::Defer);
                let unresolved = std::mem::take(&mut self.files.unresolved);
                match compiled {
                    Ok(Compiled::Deferred) => self.deferred.push((tasty.to_owned(), at)),
                    Ok(Compiled::Files(files)) => self.supplied(at, tasty, Ok(named(files)), unresolved),
                    Err(why) => self.supplied(at, tasty, Err(why), unresolved),
                }
            }
        }
    }

    /// Records the names `unresolved` the TASTy file `tasty` refers to and its universe lacks.
    fn note_unresolved(&mut self, tasty: &str, unresolved: Vec<String>) {
        if !unresolved.is_empty() {
            self.unresolved.push((tasty.to_owned(), unresolved));
        }
    }

    /// Records the NIR files `lowered` of the TASTy file `tasty` of the source `at`, or why not,
    /// in the cache, with the names `unresolved` it refers to and its universe lacks.
    fn supplied(
        &mut self,
        at: usize,
        tasty: &str,
        lowered: Result<Vec<(String, Vec<u8>)>, String>,
        unresolved: Vec<String>,
    ) {
        if let Some(cache) = self.cache(at) {
            cache.note_unresolved(tasty, &unresolved);
        }
        self.note_unresolved(tasty, unresolved);
        let cache = self.cache(at);
        match lowered {
            Ok(files) => {
                if let Some(cache) = cache {
                    cache.lowered(tasty, &files);
                }
                self.lowered.extend(files);
            }
            Err(why) => {
                if let Some(cache) = cache {
                    cache.refused(tasty, &why);
                }
                self.refuse(tasty, why);
            }
        }
    }

    /// Records why the TASTy file `tasty` was refused.
    fn refuse(&mut self, tasty: &str, why: String) {
        self.refusals.push(why.clone());
        self.refused.insert(tasty.to_owned(), why);
    }

    /// Records the refusal of `top`, looked up without NIR, if it is a class of the JDK or its
    /// object (`java.time.Duration$`).
    fn refuse_jdk_class(&mut self, top: &str) {
        let class = top.strip_suffix('$').unwrap_or(top);
        let internal = class.replace('.', "/");
        if self.files.with_jdk(|jdk| jdk.has_class(&internal)).unwrap_or_default() {
            self.refuse(class, format!("running JDK class {class}, which Scala Native's javalib lacks"));
        }
    }
}

impl vm::MissingClasses for TastyNir {
    fn nir(&mut self, top: &str) -> Option<Vec<u8>> {
        if let Some(bytes) = self.lowered.remove(top) {
            return Some(bytes);
        }
        let Some(file) = self.defining_file(top) else {
            self.refuse_jdk_class(top);
            return None;
        };
        if self.done.insert(file.top.clone()) {
            self.lower(file.source, &file.top, file.java);
        } else if let Some(why) = self.refused.get(&file.top) {
            self.refusals.push(why.clone());
        }
        self.lowered.remove(top).or_else(|| self.cache(file.source)?.nir(top))
    }

    fn missed_again(&mut self, top: &str) {
        if let Some(why) = self.refusal(top) {
            self.refusals.push(why);
        }
    }

    fn take_refusals(&mut self) -> Vec<String> {
        std::mem::take(&mut self.refusals)
    }

    fn refusal(&self, name: &str) -> Option<String> {
        tasty_names(name).into_iter().find_map(|tasty| self.refused.get(tasty).cloned())
    }

    fn deferred(&self) -> Vec<String> {
        self.deferred.iter().map(|(tasty, _)| tasty.clone()).collect()
    }

    /// Records with the names of `tasty` those of the files before, whose macros its calls may have
    /// run.
    fn supply(
        &mut self,
        tasty: &str,
        lowered: Result<Vec<(String, Vec<u8>)>, String>,
        mut unresolved: Vec<String>,
    ) {
        let Some(i) = self.deferred.iter().position(|(t, _)| t == tasty) else { return };
        let (tasty, at) = self.deferred.remove(i);
        unresolved.extend(self.unresolved.iter().flat_map(|(_, names)| names.iter().cloned()));
        unresolved.sort();
        unresolved.dedup();
        self.supplied(at, &tasty, lowered, unresolved);
    }

    fn unresolved(&self) -> &[(String, Vec<String>)] {
        &self.unresolved
    }
}

/// The names and bytes of NIR files `files`.
fn named(files: Vec<NirFile>) -> Vec<(String, Vec<u8>)> {
    files.into_iter().map(|f| (f.name, f.bytes)).collect()
}
