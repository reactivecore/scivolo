// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/core/shared/src/main/scala/coursier/core/Resolution.scala (withDependencyManagement,
//   addDependencies, projectProperties)

use std::collections::HashSet;

use super::activation::is_active;
use super::properties::{Properties, builtins, substitute, substitute_dependency};
use super::{Key, Resolver, key};
use crate::pom::{Dependency, Module, Pom};
use crate::repository::file_path;

/// A POM with its parents, active profiles and imported BOMs applied, properties not yet
/// substituted in its dependencies.
pub struct Project {
    pub module: Module,
    pub packaging: Option<String>,
    pub relocated: bool,
    /// The repository the POM came from, by index.
    pub repository: usize,
    /// The parent project, by index.
    pub parent: Option<usize>,
    /// The relocation target, the active profiles' dependencies, its own, then its parent's.
    pub dependencies: Vec<Dependency>,
    /// Its dependency management, most important first: its own and its profiles', the imported
    /// BOMs', then its parent's.
    pub overrides: Vec<Dependency>,
    /// Its parents' properties, then its own and its active profiles'.
    pub properties: Properties,
    /// `project.version` and the other properties Maven defines for a POM.
    pub builtins: Properties,
}

impl Project {
    /// Returns its properties with the built-in ones over them.
    pub fn all_properties(&self) -> Properties {
        let mut all = self.properties.clone();
        all.extend(self.builtins.clone());
        all
    }
}

impl Resolver<'_> {
    /// Returns the index of the project of `module` at `version`, loaded with its parents and
    /// imported BOMs on first use. Refuses a missing or unreadable POM and parents or imports
    /// that form a cycle.
    pub fn project(&mut self, module: &Module, version: &str) -> Result<usize, String> {
        let id = (module.clone(), version.to_owned());
        if let Some(&index) = self.index.get(&id) {
            return Ok(index);
        }
        if self.loading.contains(&id) {
            return Err(format!(
                "{}:{}:{version}: its parents or imports form a cycle",
                module.group, module.artifact
            ));
        }
        self.loading.push(id.clone());
        let project = self.load(module, version);
        self.loading.pop();
        self.projects.push(project?);
        self.index.insert(id, self.projects.len() - 1);
        Ok(self.projects.len() - 1)
    }

    /// Reads the POM of `module` at `version` from the first repository that has it and applies
    /// its parent, profiles and BOMs.
    fn load(&mut self, module: &Module, version: &str) -> Result<Project, String> {
        let coordinate = format!("{}:{}:{version}", module.group, module.artifact);
        let path = pom_path(module, version)?;
        let all: Vec<usize> = (0..self.repositories.len()).collect();
        let (repository, file) = self.find(&path)?.ok_or_else(|| self.not_found(&coordinate, &all))?;
        let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let pom = Pom::parse(&text).map_err(|e| format!("{}: {e}", file.display()))?;

        let parent = match &pom.parent {
            Some(p) => Some(self.project(&p.module, &p.version)?),
            None => None,
        };
        let (parent_properties, parent_dependencies, parent_overrides) = match parent {
            Some(index) => {
                let parent = &self.projects[index];
                let inherited = |d: &Dependency| substitute_dependency(d, &parent.builtins);
                (
                    parent.properties.clone(),
                    parent.dependencies.clone(),
                    parent.overrides.iter().map(inherited).collect::<Vec<_>>(),
                )
            }
            None => Default::default(),
        };

        let builtins = builtins(&pom);
        let ancestors = self.ancestors_properties(parent);
        let mut approximate = ancestors.clone();
        approximate.extend(pom.properties.iter().cloned());
        approximate.extend(builtins.clone());
        let profiles: Vec<_> = pom.profiles.iter().filter(|p| is_active(p, &approximate)).collect();
        let own_and_profiles =
            || pom.properties.iter().chain(profiles.iter().flat_map(|p| &p.properties)).cloned();
        let mut properties = parent_properties;
        properties.extend(own_and_profiles());
        let mut all = ancestors;
        all.extend(own_and_profiles());
        all.extend(builtins.clone());

        let mut own = Vec::from_iter(relocation_target(&pom));
        own.extend(pom.dependencies.iter().cloned());
        let is_import = |d: &Dependency| substitute(&d.scope, &all) == "import";
        let dependencies = add_dependencies(own, profiles.iter().map(|p| &p.dependencies));
        let managed = add_dependencies(pom.managed.clone(), profiles.iter().map(|p| &p.managed));
        let imports: Vec<_> = dependencies
            .iter()
            .chain(&managed)
            .filter(|d| is_import(d))
            .map(|d| substitute_dependency(d, &all))
            .collect();

        let mut overrides: Vec<_> = pom
            .managed
            .iter()
            .chain(profiles.iter().flat_map(|p| &p.managed))
            .filter(|d| !is_import(d))
            .cloned()
            .collect();
        for import in imports {
            let index = self.project(&import.module, &import.version)?;
            let bom = &self.projects[index];
            let props = bom.all_properties();
            overrides.extend(bom.overrides.iter().map(|d| substitute_dependency(d, &props)));
        }
        overrides.extend(parent_overrides);

        let mut dependencies: Vec<_> = dependencies.into_iter().filter(|d| !is_import(d)).collect();
        dependencies.extend(parent_dependencies);
        Ok(Project {
            module: Module {
                group: pom.module.group.clone(),
                artifact: substitute(&pom.module.artifact, &all),
            },
            packaging: pom.packaging.as_ref().map(|p| substitute(p, &all)),
            relocated: pom.relocation.is_some(),
            repository,
            parent,
            dependencies,
            overrides,
            properties,
            builtins,
        })
    }

    /// Merges the properties of the project at index `parent` and its ancestors, as Coursier's
    /// `parentProperties0`: the farthest ancestor's value wins.
    fn ancestors_properties(&self, parent: Option<usize>) -> Properties {
        let mut merged = Properties::new();
        let mut next = parent;
        while let Some(index) = next {
            merged.extend(self.projects[index].properties.clone());
            next = self.projects[index].parent;
        }
        merged
    }
}

/// Determines the repository path of the POM of `module` at `version`.
pub fn pom_path(module: &Module, version: &str) -> Result<String, String> {
    file_path(module, version, &format!("{}-{version}.pom", module.artifact))
}

/// Returns the dependency on the module `pom` relocates to, if it does: the fields it names, the
/// rest the project's.
fn relocation_target(pom: &Pom) -> Option<Dependency> {
    let r = pom.relocation.as_ref()?;
    let module = Module {
        group: r.group.clone().unwrap_or_else(|| pom.module.group.clone()),
        artifact: r.artifact.clone().unwrap_or_else(|| pom.module.artifact.clone()),
    };
    Some(Dependency {
        module,
        version: r.version.clone().unwrap_or_else(|| pom.version.clone()),
        ..Dependency::default()
    })
}

/// Joins `own` after the `profiles`' dependencies, the last profile first, each list without the
/// keys of those before it, as Coursier's `addDependencies`.
fn add_dependencies<'a>(
    own: Vec<Dependency>,
    profiles: impl DoubleEndedIterator<Item = &'a Vec<Dependency>>,
) -> Vec<Dependency> {
    let mut seen: HashSet<Key> = HashSet::new();
    let mut all = Vec::new();
    for list in profiles.rev().map(|l| l.as_slice()).chain([own.as_slice()]) {
        let fresh: Vec<_> = list.iter().filter(|d| !seen.contains(&key(d))).cloned().collect();
        seen.extend(fresh.iter().map(key));
        all.extend(fresh);
    }
    all
}
