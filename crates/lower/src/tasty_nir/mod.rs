//! The macro VM's provider of the NIR files a library ships only as TASTy (ADR 0130, ADR 0149).

mod cache;
mod files;

pub use cache::SOURCE as CACHE_SOURCE;
pub use files::TastyFiles;

use crate::{Compiled, MacroCalls, NirFile};
use cache::{Cache, Cached};
use rustc_hash::{FxHashMap, FxHashSet};
use std::fs::File;
use std::path::{Path, PathBuf};
use zip::ZipArchive;

/// A jar or class directory whose TASTy files are lowered; a jar has a cache entry.
enum Source {
    Jar { zip: ZipArchive<File>, cache: Cache },
    Dir(PathBuf),
}

impl Source {
    /// Opens `path`, a directory or a jar cached for universes whose jars give `classpath_key`.
    fn open(path: &Path, classpath_key: u64) -> Option<Source> {
        if path.is_dir() {
            return Some(Source::Dir(path.to_owned()));
        }
        let zip = ZipArchive::new(File::open(path).ok()?).ok()?;
        Some(Source::Jar { zip, cache: Cache::open(path, classpath_key) })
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
}

impl TastyNir {
    /// Creates the provider of the NIR files of the TASTy files of `sources`, read in universes
    /// over `library` (Scala Native's view of the libraries) and `sources`.
    pub fn new(library: &[PathBuf], sources: &[PathBuf]) -> TastyNir {
        TastyNir {
            files: TastyFiles::new(library, sources),
            sources: None,
            source_paths: sources.iter().filter(|p| p.exists()).cloned().collect(),
            lowered: FxHashMap::default(),
            done: FxHashSet::default(),
            deferred: Vec::new(),
            refused: FxHashMap::default(),
            refusals: Vec::new(),
        }
    }

    /// Lowers or reads from the cache the TASTy file `tasty` of the source `at`, or its Java class
    /// file if `java`; records why not, or the file as deferred if it has a macro call.
    fn lower(&mut self, at: usize, tasty: &str, java: bool) {
        let Some(source) = self.sources.as_ref().and_then(|s| s.get(at)) else { return };
        match source.cache().map_or(Cached::Absent, |c| c.state(tasty)) {
            Cached::Lowered => {}
            Cached::Refused(why) => self.refuse(tasty, why),
            Cached::Absent => match self.files.compile(tasty, java, MacroCalls::Defer) {
                Ok(Compiled::Deferred) => self.deferred.push((tasty.to_owned(), at)),
                Ok(Compiled::Files(files)) => self.supplied(at, tasty, Ok(named(files))),
                Err(why) => self.supplied(at, tasty, Err(why)),
            },
        }
    }

    /// Records the NIR files `lowered` of the TASTy file `tasty` of the source `at`, or why not,
    /// in the cache.
    fn supplied(&mut self, at: usize, tasty: &str, lowered: Result<Vec<(String, Vec<u8>)>, String>) {
        let cache = self.sources.as_ref().and_then(|s| s.get(at)).and_then(Source::cache);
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

    /// The source and top-level name of the TASTy file that defines NIR top-level name `top`, and
    /// whether it is a Java class file instead: that of `top`, a top-level class without TASTy.
    fn tasty_of(&mut self, top: &str) -> Option<(usize, String, bool)> {
        let (paths, jars) = (&self.source_paths, self.files.jars());
        let sources = self.sources.get_or_insert_with(|| {
            let key = cache::classpath_key(jars);
            paths.iter().filter_map(|p| Source::open(p, key)).collect()
        });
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

    fn deferred(&self) -> Vec<String> {
        self.deferred.iter().map(|(tasty, _)| tasty.clone()).collect()
    }

    fn supply(&mut self, tasty: &str, lowered: Result<Vec<(String, Vec<u8>)>, String>) {
        let Some(i) = self.deferred.iter().position(|(t, _)| t == tasty) else { return };
        let (tasty, at) = self.deferred.remove(i);
        self.supplied(at, &tasty, lowered);
    }
}

/// The names and bytes of NIR files `files`.
fn named(files: Vec<NirFile>) -> Vec<(String, Vec<u8>)> {
    files.into_iter().map(|f| (f.name, f.bytes)).collect()
}

/// The top-level names of the TASTy files that may define NIR top-level name `top`, longest
/// first: `a.B$C$` → `a.B$C`, `a.B`.
fn tasty_names(top: &str) -> Vec<&str> {
    let name = top.strip_suffix('$').unwrap_or(top);
    let start = name.rfind('.').map_or(0, |i| i + 1);
    let cuts = name[start..].match_indices('$').rev().map(|(i, _)| &name[..start + i]);
    std::iter::once(name).chain(cuts.filter(|n| n.len() > start)).collect()
}
