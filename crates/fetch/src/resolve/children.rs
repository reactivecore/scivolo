// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/core/shared/src/main/scala/coursier/core/Resolution.scala
//   (depsWithDependencyManagement0, dictForOverrideMapImpl, finalDependencies0)
//   modules/core/shared/src/main/scala/coursier/core/DependencyManagement.scala (Values.orElse)

use std::collections::HashMap;
use std::rc::Rc;

use super::project::Project;
use super::properties::{Properties, substitute_dependency};
use super::{Edge, Key, excludes, joined, key};
use crate::pom::{Dependency, Module};

/// The scopes followed; dependencies in others (`provided`, `test`, `system`, …) are left out.
const KEPT_SCOPES: [&str; 3] = ["", "compile", "runtime"];

/// A dependency management entry: what it sets for the dependencies of its key.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Managed {
    pub scope: String,
    pub version: String,
    pub exclusions: Vec<Module>,
    pub optional: Option<bool>,
}

impl Managed {
    /// Returns this entry with its empty fields taken from `other` and both exclusions.
    fn or_else(&self, other: &Managed) -> Managed {
        let pick = |a: &String, b: &String| if a.is_empty() { b.clone() } else { a.clone() };
        Managed {
            scope: pick(&self.scope, &other.scope),
            version: pick(&self.version, &other.version),
            exclusions: joined(&self.exclusions, &other.exclusions).to_vec(),
            optional: self.optional.or(other.optional),
        }
    }
}

/// Dependency management by key, as carried down from the POMs above a dependency.
pub type Overrides = HashMap<Key, Managed>;

/// Returns the dependencies of `project` reached through `edge`, as Coursier's
/// `finalDependencies0`: versions, scopes, exclusions and `optional` from `project`'s dependency
/// management and the overrides `edge` carries; dependencies in other scopes than compile and
/// runtime, optional ones and those `edge` excludes left out. Each child carries `edge`'s
/// overrides with `project`'s management under them.
pub fn children(edge: &Edge, project: &Project) -> Vec<Edge> {
    let props = project.all_properties();
    let deps: Vec<Dependency> =
        project.dependencies.iter().map(|d| substitute_dependency(d, &props)).collect();
    let management = management(&project.overrides, &props);
    let carried = Rc::new(carried(&edge.overrides, &management, &deps));

    deps.into_iter()
        .filter_map(|mut dep| {
            let k = key(&dep);
            let own = management.get(&k);
            let entry = match (edge.overrides.get(&k), own) {
                (Some(o), Some(m)) => Some(o.or_else(m)),
                (o, m) => o.or(m).cloned(),
            };
            if let Some(entry) = entry {
                let forced = edge.overrides.contains_key(&k);
                if !entry.version.is_empty() && (dep.version.is_empty() || forced) {
                    dep.version = entry.version;
                }
                dep.exclusions.extend(entry.exclusions);
            }
            if let Some(m) = own {
                if dep.scope.is_empty() {
                    dep.scope.clone_from(&m.scope);
                }
                if m.optional == Some(true) {
                    dep.optional = Some(true);
                }
            }
            let kept = KEPT_SCOPES.contains(&dep.scope.as_str()) && dep.optional != Some(true);
            (kept && !excludes(&edge.exclusions, &dep.module)).then(|| Edge {
                exclusions: joined(&dep.exclusions, &edge.exclusions),
                module: dep.module,
                version: dep.version,
                kind: dep.kind,
                classifier: dep.classifier,
                overrides: Rc::clone(&carried),
                transitive: true,
            })
        })
        .collect()
}

/// The management `entries` by key with `props` substituted; an earlier entry's fields win.
fn management(entries: &[Dependency], props: &Properties) -> Overrides {
    let mut map = Overrides::new();
    for entry in entries {
        let d = substitute_dependency(entry, props);
        let managed = Managed {
            scope: d.scope.clone(),
            version: d.version.clone(),
            exclusions: d.exclusions.clone(),
            optional: d.optional,
        };
        let merged = match map.get(&key(&d)) {
            Some(prev) => prev.or_else(&managed),
            None => managed,
        };
        map.insert(key(&d), merged);
    }
    map
}

/// The overrides passed to the children: `inherited`, then `management` entries in a kept scope,
/// without scope and `optional`, and without version where `deps` give that key another one.
fn carried(inherited: &Overrides, management: &Overrides, deps: &[Dependency]) -> Overrides {
    let mut declared: HashMap<Key, Vec<&str>> = HashMap::new();
    for d in deps.iter().filter(|d| KEPT_SCOPES.contains(&d.scope.as_str()) && !d.version.is_empty()) {
        declared.entry(key(d)).or_default().push(&d.version);
    }
    let mut carried = inherited.clone();
    for (k, m) in management.iter().filter(|(_, m)| KEPT_SCOPES.contains(&m.scope.as_str())) {
        let conflicting = !inherited.contains_key(k)
            && declared.get(k).is_some_and(|vs| vs.iter().any(|v| *v != m.version));
        let entry = Managed {
            scope: String::new(),
            version: if conflicting { String::new() } else { m.version.clone() },
            exclusions: m.exclusions.clone(),
            optional: None,
        };
        let merged = match carried.get(k) {
            Some(prev) => prev.or_else(&entry),
            None => entry,
        };
        carried.insert(k.clone(), merged);
    }
    carried
}
