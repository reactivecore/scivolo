//! The macro VM's provider of the NIR files a library ships only as TASTy (ADR 0130).

mod cache;

pub use cache::SOURCE as CACHE_SOURCE;

use crate::FromTasty;
use cache::{Cache, Cached};
use rustc_hash::{FxHashMap, FxHashSet};
use std::fs::File;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use tasty::Universe;
use tasty::defn::SCALA_NATIVE_DIR;
use zip::ZipArchive;

/// A jar or class directory whose TASTy files are lowered; a jar has a cache entry.
enum Source {
    Jar { zip: ZipArchive<File>, cache: Cache },
    Dir(PathBuf),
}

impl Source {
    /// Opens `path`, a directory or a jar cached for universes over `jars`.
    fn open(path: &Path, jars: &[PathBuf]) -> Option<Source> {
        if path.is_dir() {
            return Some(Source::Dir(path.to_owned()));
        }
        let zip = ZipArchive::new(File::open(path).ok()?).ok()?;
        Some(Source::Jar { zip, cache: Cache::open(path, jars) })
    }

    /// Whether the source holds the file at `rel`.
    fn holds(&self, rel: &str) -> bool {
        match self {
            Source::Jar { zip, .. } => zip.index_for_name(rel).is_some(),
            Source::Dir(dir) => dir.join(rel).is_file(),
        }
    }

    /// The cache entry, a jar's.
    fn cache(&self) -> Option<&Cache> {
        match self {
            Source::Jar { cache, .. } => Some(cache),
            Source::Dir(_) => None,
        }
    }
}

/// Lowers the TASTy files of jars and class directories to the NIR files a VM misses, a jar's
/// through the cache, each file once per process.
pub struct TastyNir {
    /// The jars of the universes the files are read in: the library's, then the sources.
    jars: Vec<PathBuf>,
    /// The entries of `jars` whose TASTy files are lowered, opened on the first miss.
    sources: Option<Vec<Source>>,
    /// The paths of the sources among `jars`.
    source_paths: Vec<PathBuf>,
    /// The number of library jars, before the sources in `jars`.
    library_jars: usize,
    /// The jars whose Java class files the universes read, found in the first universe.
    java_jars: Option<Vec<usize>>,
    /// NIR files lowered and not yet asked for, by top-level name.
    lowered: FxHashMap<String, Vec<u8>>,
    /// The TASTy files lowered or refused, by top-level name.
    done: FxHashSet<String>,
    /// Why TASTy files were refused, by top-level name.
    refused: FxHashMap<String, String>,
    /// The refusals not yet taken.
    refusals: Vec<String>,
}

impl TastyNir {
    /// Creates the provider of the NIR files of the TASTy files of `sources`, read in universes
    /// over `library` (Scala Native's view of the libraries) and `sources`.
    pub fn new(library: &[PathBuf], sources: &[PathBuf]) -> TastyNir {
        TastyNir {
            jars: [library, sources].concat(),
            sources: None,
            source_paths: sources.iter().filter(|p| p.exists()).cloned().collect(),
            library_jars: library.len(),
            java_jars: None,
            lowered: FxHashMap::default(),
            done: FxHashSet::default(),
            refused: FxHashMap::default(),
            refusals: Vec::new(),
        }
    }

    /// Lowers or reads from the cache the TASTy file `tasty` of the source `at`, or its Java class
    /// file if `java`; records why not.
    fn lower(&mut self, at: usize, tasty: &str, java: bool) {
        let Some(source) = self.sources.as_ref().and_then(|s| s.get(at)) else { return };
        let why = match source.cache().map_or(Cached::Absent, |c| c.state(tasty)) {
            Cached::Lowered => return,
            Cached::Refused(why) => why,
            Cached::Absent => {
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
                    if java { from.compile_java(tasty) } else { from.compile(tasty) }
                }));
                let why = match compiled {
                    Ok(Ok(files)) => {
                        let files: Vec<(String, Vec<u8>)> =
                            files.into_iter().map(|f| (f.name, f.bytes)).collect();
                        if let Some(cache) = source.cache() {
                            cache.lowered(tasty, &files);
                        }
                        return self.lowered.extend(files);
                    }
                    Ok(Err(refusal)) => refusal.what,
                    Err(_) => format!("an unreadable library ({tasty})"),
                };
                if let Some(cache) = source.cache() {
                    cache.refused(tasty, &why);
                }
                why
            }
        };
        self.refusals.push(why.clone());
        self.refused.insert(tasty.to_owned(), why);
    }

    /// The source and top-level name of the TASTy file that defines NIR top-level name `top`, and
    /// whether it is a Java class file instead: that of `top`, a top-level class without TASTy.
    fn tasty_of(&mut self, top: &str) -> Option<(usize, String, bool)> {
        let (paths, jars) = (&self.source_paths, &self.jars);
        let sources =
            self.sources.get_or_insert_with(|| paths.iter().filter_map(|p| Source::open(p, jars)).collect());
        let tasty = tasty_names(top).into_iter().find_map(|name| {
            let rel = format!("{}.tasty", name.replace('.', "/"));
            let at = sources.iter().position(|s| s.holds(&rel))?;
            Some((at, name.to_owned(), false))
        });
        tasty.or_else(|| {
            let rel = format!("{}.class", top.replace('.', "/"));
            let at = sources.iter().position(|s| s.holds(&rel)).filter(|_| !top.contains('$'))?;
            Some((at, top.to_owned(), true))
        })
    }
}

impl vm::MissingClasses for TastyNir {
    fn nir(&mut self, top: &str) -> Option<Vec<u8>> {
        if let Some(bytes) = self.lowered.remove(top) {
            return Some(bytes);
        }
        let (at, tasty, java) = self.tasty_of(top)?;
        if self.done.insert(tasty.clone()) {
            self.lower(at, &tasty, java);
        } else if let Some(why) = self.refused.get(&tasty) {
            self.refusals.push(why.clone());
        }
        self.lowered.remove(top).or_else(|| self.sources.as_ref()?.get(at)?.cache()?.nir(top))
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
}

/// The jars of universe `u` over `jars` jars whose Java class files a universe of Scala Native's
/// view reads: those of the library, its first `library_jars` jars, with Scala Native's API, and
/// the sources.
fn java_jars_of(u: &Universe, (library_jars, jars): (usize, usize)) -> Vec<usize> {
    let native = |i: usize| u.tasty_paths(i).iter().any(|p| p.starts_with(SCALA_NATIVE_DIR));
    (0..library_jars).filter(|&i| native(i)).chain(library_jars..jars).collect()
}

/// The top-level names of the TASTy files that may define NIR top-level name `top`, longest
/// first: `a.B$C$` → `a.B$C`, `a.B`.
fn tasty_names(top: &str) -> Vec<&str> {
    let name = top.strip_suffix('$').unwrap_or(top);
    let start = name.rfind('.').map_or(0, |i| i + 1);
    let cuts = name[start..].match_indices('$').rev().map(|(i, _)| &name[..start + i]);
    std::iter::once(name).chain(cuts.filter(|n| n.len() > start)).collect()
}
