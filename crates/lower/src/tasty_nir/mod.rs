//! The macro VM's provider of the NIR files a library ships only as TASTy (ADR 0130).

mod cache;

pub use cache::SOURCE as CACHE_SOURCE;

use crate::FromTasty;
use cache::{Cache, Cached};
use rustc_hash::{FxHashMap, FxHashSet};
use std::fs::File;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use tasty::Universe;
use zip::ZipArchive;

/// A jar whose TASTy files are lowered, with its cache entry.
struct Source {
    zip: ZipArchive<File>,
    cache: Cache,
}

/// Lowers the TASTy files of jars to the NIR files a VM misses, through the cache, each file
/// once per process.
pub struct TastyNir {
    /// The jars of the universes the files are read in: the library's, then the sources.
    jars: Vec<PathBuf>,
    /// The jars of `jars` whose TASTy files are lowered, opened on the first miss.
    sources: Option<Vec<Source>>,
    /// The paths of the sources among `jars`.
    source_paths: Vec<PathBuf>,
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
            source_paths: sources.iter().filter(|p| p.is_file()).cloned().collect(),
            lowered: FxHashMap::default(),
            done: FxHashSet::default(),
            refused: FxHashMap::default(),
            refusals: Vec::new(),
        }
    }

    /// Lowers or reads from the cache the TASTy file `tasty` of the source `at`; records why not.
    fn lower(&mut self, at: usize, tasty: &str) {
        let Some(source) = self.sources.as_ref().and_then(|s| s.get(at)) else { return };
        let why = match source.cache.state(tasty) {
            Cached::Lowered => return,
            Cached::Refused(why) => why,
            Cached::Absent => {
                let jars = &self.jars;
                let mut open = || Universe::open(jars).unwrap_or_else(|e| panic!("{e:?}"));
                let compiled = catch_unwind(AssertUnwindSafe(|| FromTasty::new(&mut open).compile(tasty)));
                let why = match compiled {
                    Ok(Ok(files)) => {
                        let files: Vec<(String, Vec<u8>)> =
                            files.into_iter().map(|f| (f.name, f.bytes)).collect();
                        source.cache.lowered(tasty, &files);
                        return self.lowered.extend(files);
                    }
                    Ok(Err(refusal)) => refusal.what,
                    Err(_) => format!("an unreadable library ({tasty})"),
                };
                source.cache.refused(tasty, &why);
                why
            }
        };
        self.refusals.push(why.clone());
        self.refused.insert(tasty.to_owned(), why);
    }

    /// The source and top-level name of the TASTy file that defines NIR top-level name `top`.
    fn tasty_of(&mut self, top: &str) -> Option<(usize, String)> {
        let (paths, jars) = (&self.source_paths, &self.jars);
        let sources = self.sources.get_or_insert_with(|| {
            let open = |p: &PathBuf| {
                Some(Source { zip: ZipArchive::new(File::open(p).ok()?).ok()?, cache: Cache::open(p, jars) })
            };
            paths.iter().filter_map(open).collect()
        });
        tasty_names(top).into_iter().find_map(|name| {
            let rel = format!("{}.tasty", name.replace('.', "/"));
            let at = sources.iter().position(|s| s.zip.index_for_name(&rel).is_some())?;
            Some((at, name.to_owned()))
        })
    }
}

impl vm::MissingClasses for TastyNir {
    fn nir(&mut self, top: &str) -> Option<Vec<u8>> {
        if let Some(bytes) = self.lowered.remove(top) {
            return Some(bytes);
        }
        let (at, tasty) = self.tasty_of(top)?;
        if self.done.insert(tasty.clone()) {
            self.lower(at, &tasty);
        } else if let Some(why) = self.refused.get(&tasty) {
            self.refusals.push(why.clone());
        }
        self.lowered.remove(top).or_else(|| self.sources.as_ref()?.get(at)?.cache.nir(top))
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

/// The top-level names of the TASTy files that may define NIR top-level name `top`, longest
/// first: `a.B$C$` → `a.B$C`, `a.B`.
fn tasty_names(top: &str) -> Vec<&str> {
    let name = top.strip_suffix('$').unwrap_or(top);
    let start = name.rfind('.').map_or(0, |i| i + 1);
    let cuts = name[start..].match_indices('$').rev().map(|(i, _)| &name[..start + i]);
    std::iter::once(name).chain(cuts.filter(|n| n.len() > start)).collect()
}
