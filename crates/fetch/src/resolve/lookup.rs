//! Looks files up in the repositories, each once, many of them in parallel.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::Resolver;
use super::project::pom_path;
use crate::pom::{Module, Pom};
use crate::repository::Repository;

/// The most files fetched at once.
const MAX_PARALLEL_FETCHES: usize = 8;

/// A file to look up: its repository path and the repositories to try, by index, in order.
pub struct Lookup {
    pub repositories: Vec<usize>,
    pub path: String,
}

/// The answer of one repository for one path: the file on this machine, if it has it.
type Answer = Result<Option<PathBuf>, String>;

impl Resolver<'_> {
    /// Returns the file at repository path `path` in repository `repository`, asking the
    /// repository only the first time.
    pub fn lookup(&mut self, repository: usize, path: &str) -> Answer {
        let key = (repository, path.to_owned());
        if let Some(answer) = self.found.get(&key) {
            return answer.clone();
        }
        let answer = self.repositories[repository].file(path, self.cache);
        self.found.insert(key, answer.clone());
        answer
    }

    /// Returns the first repository that has file `path`, by index, and the file; a repository
    /// that fails is passed over. Refuses the path when none has it and one failed.
    pub fn find(&mut self, path: &str) -> Result<Option<(usize, PathBuf)>, String> {
        let mut errors = Vec::new();
        for i in 0..self.repositories.len() {
            match self.lookup(i, path) {
                Ok(Some(file)) => return Ok(Some((i, file))),
                Ok(None) => {}
                Err(e) => errors.push(e),
            }
        }
        if errors.is_empty() { Ok(None) } else { Err(errors.join("\n")) }
    }

    /// Returns the message for `what` missing from the `repositories`, by index.
    pub fn not_found(&self, what: &str, repositories: &[usize]) -> String {
        let names: Vec<String> = repositories.iter().map(|&r| self.repositories[r].to_string()).collect();
        let offline = if self.cache.offline { " (offline: only cached files were read)" } else { "" };
        format!("{what}: not found in {}{offline}", names.join(", "))
    }

    /// Fetches the POMs of `coordinates`, then those of the parents and BOMs they name, a level at
    /// a time, each level many at once. Does nothing when every repository is a directory.
    pub fn prefetch_tree(&mut self, mut coordinates: Vec<(Module, String)>) {
        if self.repositories.iter().all(|r| matches!(r, Repository::Local(_))) {
            return;
        }
        let all: Vec<usize> = (0..self.repositories.len()).collect();
        while !coordinates.is_empty() {
            let paths: Vec<String> = coordinates.iter().filter_map(|(m, v)| pom_path(m, v).ok()).collect();
            let lookups = paths.iter().map(|path| Lookup { repositories: all.clone(), path: path.clone() });
            self.prefetch(lookups.collect());
            let found: Vec<PathBuf> = paths.iter().filter_map(|path| self.found_somewhere(path)).collect();
            let fresh: Vec<PathBuf> =
                found.into_iter().filter(|file| self.expanded.insert(file.clone())).collect();
            coordinates = fresh
                .iter()
                .flat_map(|file| named_poms(file))
                .filter(|(m, v)| pom_path(m, v).is_ok_and(|p| !self.found.contains_key(&(0, p))))
                .collect();
        }
    }

    /// Returns the file of repository path `path` from the first repository that had it, among
    /// the answers so far.
    fn found_somewhere(&self, path: &str) -> Option<PathBuf> {
        (0..self.repositories.len()).find_map(|r| {
            self.found.get(&(r, path.to_owned())).and_then(|a| a.as_ref().ok().cloned().flatten())
        })
    }

    /// Looks up `lookups` not answered yet, at most [`MAX_PARALLEL_FETCHES`] at once, each in its
    /// repositories in order until one has it, past those that fail, and remembers the answers for [`Self::lookup`].
    /// Does nothing when every repository is a directory.
    pub fn prefetch(&mut self, mut lookups: Vec<Lookup>) {
        if self.repositories.iter().all(|r| matches!(r, Repository::Local(_))) {
            return;
        }
        lookups.retain(|l| {
            l.repositories.first().is_some_and(|&r| !self.found.contains_key(&(r, l.path.clone())))
        });
        lookups.sort_by(|a, b| a.path.cmp(&b.path));
        lookups.dedup_by(|a, b| a.path == b.path && a.repositories == b.repositories);
        if lookups.len() < 2 {
            return;
        }

        let (repositories, cache) = (self.repositories, self.cache);
        let next = AtomicUsize::new(0);
        let work = || {
            let mut answers = Vec::new();
            while let Some(l) = lookups.get(next.fetch_add(1, Ordering::Relaxed)) {
                for &r in &l.repositories {
                    let answer = repositories[r].file(&l.path, cache);
                    let done = matches!(answer, Ok(Some(_)));
                    answers.push(((r, l.path.clone()), answer));
                    if done {
                        break;
                    }
                }
            }
            answers
        };
        let answers: Vec<_> = std::thread::scope(|s| {
            let workers: Vec<_> =
                (0..MAX_PARALLEL_FETCHES.min(lookups.len())).map(|_| s.spawn(work)).collect();
            workers
                .into_iter()
                .flat_map(|w| w.join().unwrap_or_else(|p| std::panic::resume_unwind(p)))
                .collect()
        });
        self.found.extend(answers);
    }
}

/// Reads the parent and the BOMs with fixed coordinates that the POM in `file` names; none when
/// it does not parse.
fn named_poms(file: &Path) -> Vec<(Module, String)> {
    let Some(pom) = std::fs::read_to_string(file).ok().and_then(|t| Pom::parse(&t).ok()) else {
        return Vec::new();
    };
    let boms = pom.managed.into_iter().filter(|d| d.scope == "import").map(|d| (d.module, d.version));
    let fixed = |(m, v): &(Module, String)| ![&m.group, &m.artifact, v].iter().any(|p| p.contains("${"));
    pom.parent.map(|p| (p.module, p.version)).into_iter().chain(boms).filter(fixed).collect()
}
