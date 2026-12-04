// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/core/shared/src/main/scala/coursier/core/PropertyExpr.scala

use std::collections::BTreeMap;

use crate::pom::{Dependency, Module};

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
    expand(text, props, &mut Vec::new()).unwrap_or_else(|| text.to_owned())
}

/// `dep` with properties substituted in its coordinates, scope, type, classifier and exclusions;
/// its version also trimmed.
pub fn substitute_dependency(dep: &Dependency, props: &Properties) -> Dependency {
    let module =
        |m: &Module| Module { group: substitute(&m.group, props), artifact: substitute(&m.artifact, props) };
    Dependency {
        module: module(&dep.module),
        version: substitute(&dep.version, props).trim().to_owned(),
        scope: substitute(&dep.scope, props),
        kind: substitute(&dep.kind, props),
        classifier: substitute(&dep.classifier, props),
        optional: dep.optional,
        exclusions: dep.exclusions.iter().map(module).collect(),
    }
}

/// `text` with its references expanded; `active` holds the names being expanded. `None` when the
/// result outgrows [`MAX_SUBSTITUTED_LEN`].
fn expand(text: &str, props: &Properties, active: &mut Vec<String>) -> Option<String> {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some(end) = rest.find('}') else { break };
        let (reference, name) = (&rest[..=end], &rest[2..end]);
        match props.get(name) {
            Some(value) if !active.iter().any(|a| a == name) => {
                active.push(name.to_owned());
                out.push_str(&expand(value, props, active)?);
                active.pop();
            }
            _ => out.push_str(reference),
        }
        rest = &rest[end + 1..];
        if out.len() > MAX_SUBSTITUTED_LEN {
            return None;
        }
    }
    out.push_str(rest);
    (out.len() <= MAX_SUBSTITUTED_LEN).then_some(out)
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
}
