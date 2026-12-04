// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/core/shared/src/main/scala/coursier/core/PropertyExpr.scala

use std::collections::{BTreeMap, HashMap};

use crate::pom::{Dependency, Module, Pom};

/// POM properties by name.
pub type Properties = BTreeMap<String, String>;

/// The longest text a substitution may produce; a longer one stays as written.
const MAX_SUBSTITUTED_LEN: usize = 1 << 16;

/// Replaces each `${name}` in `text` by the value of `name` in `props`, recursively; unknown names,
/// cycles and results longer than [`MAX_SUBSTITUTED_LEN`] stay as written.
pub fn substitute(text: &str, props: &Properties) -> String {
    if !text.contains("${") {
        return text.to_owned();
    }
    let mut expansion = Expansion { props, active: Vec::new(), done: HashMap::new(), cyclic: false };
    expansion.expand(text).unwrap_or_else(|| text.to_owned())
}

/// Substitutes `props` in the group and artifact of `module`.
pub fn substitute_module(module: &Module, props: &Properties) -> Module {
    Module { group: substitute(&module.group, props), artifact: substitute(&module.artifact, props) }
}

/// Substitutes `props` in the coordinates, scope, type, classifier and exclusions of `dep`, and
/// trims its version.
pub fn substitute_dependency(dep: &Dependency, props: &Properties) -> Dependency {
    Dependency {
        module: substitute_module(&dep.module, props),
        version: substitute(&dep.version, props).trim().to_owned(),
        scope: substitute(&dep.scope, props),
        kind: substitute(&dep.kind, props),
        classifier: substitute(&dep.classifier, props),
        optional: dep.optional,
        exclusions: dep.exclusions.iter().map(|e| substitute_module(e, props)).collect(),
    }
}

/// Determines the properties Maven defines for `pom`: `project.groupId`, `project.version`,
/// `pom.version`, `parent.version` and the like.
pub fn builtins(pom: &Pom) -> Properties {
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

/// One substitution: the properties, the names being expanded, and the values of names already
/// expanded without meeting a cycle.
struct Expansion<'p> {
    props: &'p Properties,
    active: Vec<String>,
    done: HashMap<String, String>,
    cyclic: bool,
}

impl Expansion<'_> {
    /// Expands the references in `text`; `None` when the result outgrows [`MAX_SUBSTITUTED_LEN`].
    fn expand(&mut self, text: &str) -> Option<String> {
        let mut out = String::new();
        let mut rest = text;
        while let Some(start) = rest.find("${") {
            out.push_str(&rest[..start]);
            rest = &rest[start..];
            let Some(end) = rest.find('}') else { break };
            let (reference, name) = (&rest[..=end], &rest[2..end]);
            match self.value(name)? {
                Some(value) => out.push_str(&value),
                None => out.push_str(reference),
            }
            rest = &rest[end + 1..];
            if out.len() > MAX_SUBSTITUTED_LEN {
                return None;
            }
        }
        out.push_str(rest);
        (out.len() <= MAX_SUBSTITUTED_LEN).then_some(out)
    }

    /// Returns the expanded value of property `name`: `Some(None)` when it is unknown or being
    /// expanded, `None` when it outgrows [`MAX_SUBSTITUTED_LEN`].
    fn value(&mut self, name: &str) -> Option<Option<String>> {
        if let Some(value) = self.done.get(name) {
            return Some(Some(value.clone()));
        }
        let Some(raw) = self.props.get(name) else { return Some(None) };
        if self.active.iter().any(|a| a == name) {
            self.cyclic = true;
            return Some(None);
        }

        let outer_cyclic = std::mem::take(&mut self.cyclic);
        self.active.push(name.to_owned());
        let value = self.expand(raw);
        self.active.pop();
        if let Some(value) = &value
            && !self.cyclic
        {
            self.done.insert(name.to_owned(), value.clone());
        }
        self.cyclic |= outer_cyclic;
        value.map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn substitutes_recursively_and_keeps_unknown_names_and_cycles() {
        let props: Properties = [("a", "${b}.1"), ("b", "2"), ("c", "${c}"), ("big", "${big2}${big2}")]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
        assert_eq!(substitute("v${a}-${x}-${c}-${", &props), "v2.1-${x}-${c}-${");
        let mut bomb = props.clone();
        bomb.insert("big2".into(), "x".repeat(MAX_SUBSTITUTED_LEN));
        assert_eq!(substitute("${big}", &bomb), "${big}");
    }

    #[test]
    fn expands_each_property_once() {
        let mut props: Properties =
            (0..64).map(|i| (format!("p{i}"), format!("${{p{}}}${{p{}}}", i + 1, i + 1))).collect();
        props.insert("p64".into(), String::new());
        assert_eq!(substitute("1${p0}", &props), "1");
    }
}
