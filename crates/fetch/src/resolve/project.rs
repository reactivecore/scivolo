// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/core/shared/src/main/scala/coursier/core/Resolution.scala (withDependencyManagement,
//   addDependencies, projectProperties)

use std::collections::HashSet;

use super::activation::is_active;
use super::properties::{Properties, substitute, substitute_dependency};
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
        let path = file_path(module, version, &format!("{}-{version}.pom", module.artifact))?;
        let (repository, file) = self
            .find(&path)?
            .ok_or_else(|| format!("{coordinate}: not found in {}", self.repository_names()))?;
        let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let pom = Pom::parse(&text).map_err(|e| format!("{}: {e}", file.display()))?;

        let parent = match &pom.parent {
            Some(p) => {
                let index = self.project(&p.module, &p.version)?;
                let parent = &self.projects[index];
                let inherited = |d: &Dependency| substitute_dependency(d, &parent.builtins);
                Some((
                    parent.properties.clone(),
                    parent.dependencies.clone(),
                    parent.overrides.iter().map(inherited).collect(),
                ))
            }
            None => None,
        };
        let (parent_properties, parent_dependencies, parent_overrides): (Properties, Vec<_>, Vec<_>) =
            parent.unwrap_or_default();

        let builtins = builtins(&pom);
        let mut approximate = parent_properties.clone();
        approximate.extend(pom.properties.iter().cloned());
        approximate.extend(builtins.clone());
        let profiles: Vec<_> = pom.profiles.iter().filter(|p| is_active(p, &approximate)).collect();
        let mut properties = parent_properties;
        properties.extend(pom.properties.iter().cloned());
        properties.extend(profiles.iter().flat_map(|p| p.properties.iter().cloned()));
        let mut all = properties.clone();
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
            dependencies,
            overrides,
            properties,
            builtins,
        })
    }
}

/// The dependency on the module `pom` relocates to, if it does: the fields it names, the rest the
/// project's.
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

/// `own` after the `profiles`' dependencies, the last profile first, each list without the keys
/// of those before it.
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

/// The properties Maven defines for `pom`: `project.groupId`, `project.version`, `pom.version`,
/// `parent.version` and the like.
fn builtins(pom: &Pom) -> Properties {
    let mut props = Properties::new();
    let packaging = pom.packaging.clone().unwrap_or_else(|| "jar".into());
    for prefix in ["", "pom.", "project."] {
        props.insert(format!("{prefix}groupId"), pom.module.group.clone());
        props.insert(format!("{prefix}artifactId"), pom.module.artifact.clone());
        props.insert(format!("{prefix}version"), pom.version.clone());
    }
    props.insert("project.packaging".into(), packaging);
    if let Some(parent) = &pom.parent {
        for prefix in ["parent.", "project.parent."] {
            props.insert(format!("{prefix}groupId"), parent.module.group.clone());
            props.insert(format!("{prefix}artifactId"), parent.module.artifact.clone());
            props.insert(format!("{prefix}version"), parent.version.clone());
        }
    }
    props
}
