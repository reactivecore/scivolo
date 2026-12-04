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
use walk::Identity;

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
/// - Dependencies: those in scope default, compile and runtime, not optional, not excluded on the
///   path to them; each POM's dependency management applies to its whole subtree.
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
struct Edge {
    module: Module,
    version: String,
    kind: String,
    classifier: String,
    exclusions: Rc<[Module]>,
    overrides: Rc<Overrides>,
    transitive: bool,
}

/// The key dependency management uses: module, type (`jar` when empty) and classifier.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key(Module, String, String);

impl Key {
    /// Determines whether a part of the key refers to a property.
    fn has_properties(&self) -> bool {
        [&self.0.group, &self.0.artifact, &self.1, &self.2].iter().any(|p| p.contains("${"))
    }

    /// Returns the key as `group:artifact:type:classifier`.
    fn repr(&self) -> String {
        format!("{}:{}:{}:{}", self.0.group, self.0.artifact, self.1, self.2)
    }
}

/// Returns the dependency management key of `dep`.
fn key(dep: &Dependency) -> Key {
    let kind = if dep.kind.is_empty() { "jar" } else { &dep.kind };
    Key(dep.module.clone(), kind.to_owned(), dep.classifier.clone())
}

/// Determines whether `exclusions` leave out `module`; `module` may itself hold `*`.
fn excludes(exclusions: &[Module], module: &Module) -> bool {
    exclusions.iter().any(|e| {
        (e.group == "*" || e.group == module.group) && (e.artifact == "*" || e.artifact == module.artifact)
    })
}

/// Joins the exclusions of `a` and `b`, sorted, without duplicates.
fn joined(a: &[Module], b: &[Module]) -> Rc<[Module]> {
    let mut all: Vec<Module> = a.iter().chain(b).cloned().collect();
    all.sort();
    all.dedup();
    all.into()
}

/// The resolution of one request: the repositories and the projects loaded from them.
struct Resolver<'r> {
    repositories: &'r [Repository],
    projects: Vec<Project>,
    index: HashMap<(Module, String), usize>,
    loading: Vec<(Module, String)>,
}

impl Resolver<'_> {
    /// Selects versions until a walk selects those it walked with, as Coursier's
    /// `nextIfNoMissing`, then lists the files in the order of a walk that tells edges apart only
    /// by their exclusions.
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
            let walk = self.walk(&roots, &selected, Identity::WithOverrides)?;
            if walk.selected == selected {
                let order = self.walk(&roots, &selected, Identity::WithoutOverrides)?;
                return self.files(&order.reached, &selected);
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
