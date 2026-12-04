// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/core/shared/src/main/scala/coursier/core/Resolution.scala (nextIfNoMissing)

//! Resolution of Maven dependencies as `coursier fetch` does it: versions, the dependency graph
//! and the files of its modules.

mod activation;
mod children;
mod files;
mod project;
mod properties;
mod walk;

use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use children::Overrides;
use project::Project;

use crate::pom::{Coordinate, Dependency, Module};
use crate::repository::Repository;

/// The most rounds of version selection before resolution gives up, as Coursier's command line.
const MAX_ROUNDS: usize = 100;

/// What to resolve: the root modules and the modules to leave out everywhere (`*` for any group
/// or artifact).
pub struct Request {
    pub roots: Vec<Root>,
    pub exclusions: Vec<Module>,
}

/// A module to resolve, and whether to follow its dependencies.
pub struct Root {
    pub coordinate: Coordinate,
    pub transitive: bool,
}

/// Resolves `request` against `repositories`, tried in order, as `coursier fetch` does, and
/// returns the files on this machine, in Coursier's order.
///
/// - Versions: the highest one asked for a module wins, the roots' too; a request made only by a
///   version that lost does not count.
/// - Dependencies: those in scope compile and runtime, not optional, not excluded on the path to
///   them; each POM's dependency management applies to its whole subtree (Coursier's overrides,
///   unlike Maven, which applies only the root's).
/// - Order: breadth first from the roots in order, each module's files once.
///
/// Refuses version ranges, `latest.*` and empty versions, missing POMs, required files that are
/// missing, and versions that do not settle within [`MAX_ROUNDS`] rounds.
pub fn resolve(repositories: &[Repository], request: &Request) -> Result<Vec<PathBuf>, String> {
    let mut resolver =
        Resolver { repositories, projects: Vec::new(), index: HashMap::new(), loading: Vec::new() };
    resolver.run(request)
}

/// A dependency as the graph walk follows it: the module, the version asked for, the type and
/// classifier, the modules excluded below it, the dependency management carried down to it, and
/// whether its dependencies are followed.
#[derive(Clone)]
pub struct Edge {
    pub module: Module,
    pub version: String,
    pub kind: String,
    pub classifier: String,
    pub exclusions: Rc<[Module]>,
    pub overrides: Rc<Overrides>,
    pub transitive: bool,
}

/// The key dependency management uses: module, type (`jar` when empty) and classifier.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key(Module, String, String);

/// Returns the dependency management key of `dep`.
pub fn key(dep: &Dependency) -> Key {
    let kind = if dep.kind.is_empty() { "jar" } else { &dep.kind };
    Key(dep.module.clone(), kind.to_owned(), dep.classifier.clone())
}

/// Whether `exclusions` leave out `module`.
pub fn excludes(exclusions: &[Module], module: &Module) -> bool {
    exclusions.iter().any(|e| {
        (e.group == "*" || e.group == module.group) && (e.artifact == "*" || e.artifact == module.artifact)
    })
}

/// The exclusions of `a` and `b`, sorted, without duplicates.
pub fn joined(a: &[Module], b: &[Module]) -> Rc<[Module]> {
    let mut all: Vec<Module> = a.iter().chain(b).cloned().collect();
    all.sort();
    all.dedup();
    all.into()
}

/// The resolution of one request: the repositories and the projects loaded from them.
pub struct Resolver<'r> {
    repositories: &'r [Repository],
    projects: Vec<Project>,
    index: HashMap<(Module, String), usize>,
    loading: Vec<(Module, String)>,
}

impl Resolver<'_> {
    /// Selects versions until a walk selects those it walked with, then lists the walk's files.
    fn run(&mut self, request: &Request) -> Result<Vec<PathBuf>, String> {
        let exclusions = joined(&request.exclusions, &[]);
        let empty = Rc::new(Overrides::new());
        let roots: Vec<Edge> = request
            .roots
            .iter()
            .filter(|r| !excludes(&exclusions, &r.coordinate.module))
            .map(|r| Edge {
                module: r.coordinate.module.clone(),
                version: r.coordinate.version.clone(),
                kind: String::new(),
                classifier: String::new(),
                exclusions: Rc::clone(&exclusions),
                overrides: Rc::clone(&empty),
                transitive: r.transitive,
            })
            .collect();

        let mut selected = HashMap::new();
        for _ in 0..MAX_ROUNDS {
            let walk = self.walk(&roots, &selected)?;
            if walk.selected == selected {
                return self.files(&walk.reached, &selected);
            }
            selected = walk.selected;
        }
        Err(format!("the versions did not settle within {MAX_ROUNDS} rounds"))
    }

    /// Returns the first repository that has file `path`, by index, and the file.
    fn find(&self, path: &str) -> Result<Option<(usize, PathBuf)>, String> {
        for (i, repository) in self.repositories.iter().enumerate() {
            if let Some(file) = repository.file(path)? {
                return Ok(Some((i, file)));
            }
        }
        Ok(None)
    }

    /// Returns the repositories, for messages.
    fn repository_names(&self) -> String {
        self.repositories.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(", ")
    }
}
