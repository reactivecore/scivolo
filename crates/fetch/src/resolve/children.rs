// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/core/shared/src/main/scala/coursier/core/Resolution.scala
//   (depsWithDependencyManagement0, dictForOverrideMapImpl, finalDependencies0)
//   modules/core/shared/src/main/scala/coursier/core/DependencyManagement.scala (Values.orElse)

use std::collections::HashMap;
use std::rc::Rc;

use super::project::Project;
use super::properties::{Properties, substitute, substitute_dependency, substitute_module};
use super::{Edge, Key, excludes, joined, key};
use crate::pom::{Dependency, Module};

/// The scopes followed; dependencies in others (`provided`, `test`, `system`, …) are left out.
const KEPT_SCOPES: [&str; 4] = ["", "compile", "runtime", "default"];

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
/// `finalDependencies0` and `depsWithDependencyManagement0`: versions, scopes, exclusions and
/// `optional` from `project`'s dependency management and the overrides `edge` carries, both with
/// `project`'s properties substituted; dependencies in other scopes than default, compile and
/// runtime, optional ones and those `edge` excludes left out. Each child carries `edge`'s
/// overrides as written with `project`'s management under them.
pub fn children(edge: &Edge, project: &Project) -> Vec<Edge> {
    let props = project.all_properties();
    let deps: Vec<Dependency> =
        project.dependencies.iter().map(|d| substitute_dependency(d, &props)).collect();
    let management = with_properties(&management(&project.overrides), &props);
    let overrides = with_properties(&edge.overrides, &props);
    let carried = Rc::new(carried(&edge.overrides, &management, &deps));

    deps.into_iter()
        .filter_map(|mut dep| {
            let k = key(&dep);
            let own = management.get(&k);
            let entry = match (overrides.get(&k), own) {
                (Some(o), Some(m)) => Some(o.or_else(m)),
                (o, m) => o.or(m).cloned(),
            };
            if let Some(entry) = entry {
                let forced = overrides.contains_key(&k);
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

/// Collects the management `entries` by key as written; an earlier entry's fields win.
fn management(entries: &[Dependency]) -> Overrides {
    let mut map = Overrides::new();
    for d in entries {
        let managed = Managed {
            scope: d.scope.clone(),
            version: d.version.clone(),
            exclusions: d.exclusions.clone(),
            optional: d.optional,
        };
        merge(&mut map, key(d), managed);
    }
    map
}

/// Substitutes `props` in the keys and values of `raw`, as Coursier's `withProperties`: the
/// entries whose key holds no property first, then the others by key text; an entry whose key
/// becomes one already there only fills that entry's empty fields.
fn with_properties(raw: &Overrides, props: &Properties) -> Overrides {
    let value = |m: &Managed| Managed {
        scope: substitute(&m.scope, props),
        version: substitute(&m.version, props).trim().to_owned(),
        exclusions: m.exclusions.iter().map(|e| substitute_module(e, props)).collect(),
        optional: m.optional,
    };
    let (mut with, plain): (Vec<_>, Vec<_>) = raw.iter().partition(|(k, _)| k.has_properties());
    let mut map: Overrides = plain.into_iter().map(|(k, m)| (k.clone(), value(m))).collect();
    with.sort_by_cached_key(|(k, _)| k.repr());
    for (k, m) in with {
        let k = Key(substitute_module(&k.0, props), substitute(&k.1, props), substitute(&k.2, props));
        merge(&mut map, k, value(m));
    }
    map
}

/// Adds `managed` under `key` to `map`, only filling the empty fields of an entry already there.
fn merge(map: &mut Overrides, key: Key, managed: Managed) {
    let merged = match map.get(&key) {
        Some(prev) => prev.or_else(&managed),
        None => managed,
    };
    map.insert(key, merged);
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
        merge(&mut carried, k.clone(), entry);
    }
    carried
}
