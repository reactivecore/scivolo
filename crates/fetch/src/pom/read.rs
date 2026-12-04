// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/core/shared/src/main/scala/coursier/maven/PomParser.scala

use roxmltree::{Document, Node, ParsingOptions};

use super::entities::html_to_xml;
use super::*;

/// Reads the POM in `text`; see [`Pom::parse`].
pub fn pom(text: &str) -> Result<Pom, String> {
    let text = html_to_xml(text);
    let options = ParsingOptions { allow_dtd: true, ..ParsingOptions::default() };
    let doc = Document::parse_with_options(&text, options).map_err(|e| format!("not a POM: {e}"))?;
    let project = doc.root_element();
    if project.tag_name().name() != "project" {
        return Err("not a POM: no <project>".into());
    }

    let parent_group = last_text(project, &["parent", "groupId"]);
    let parent_artifact = last_text(project, &["parent", "artifactId"]);
    let parent_version = last_text(project, &["parent", "version"]).unwrap_or_default();
    let fallback = |own: Option<String>, parent: Option<&String>| {
        own.filter(|v| !v.is_empty()).or_else(|| parent.filter(|v| !v.is_empty()).cloned())
    };
    let group =
        fallback(last_text(project, &["groupId"]), parent_group.as_ref()).ok_or("No organization found")?;
    let artifact = last_text(project, &["artifactId"]).ok_or("No artifactId found")?;
    let version =
        fallback(last_text(project, &["version"]), Some(&parent_version)).ok_or("No version found")?;
    valid("groupId", &group)?;
    valid("artifactId", &artifact)?;
    valid("version", &version)?;

    let parent_module = match (parent_group, parent_artifact) {
        (Some(g), Some(a)) if valid("", &g).is_ok() && valid("", &a).is_ok() => {
            Some(Module { group: g, artifact: a })
        }
        _ => None,
    };
    if parent_module.as_ref().is_some_and(|m| m.group.is_empty()) {
        return Err("Parent organization missing".into());
    }
    if parent_module.is_some() && parent_version.is_empty() {
        return Err("No parent version found".into());
    }
    let parent = parent_module
        .filter(|_| valid("", &parent_version).is_ok())
        .map(|module| Coordinate { module, version: parent_version });

    Ok(Pom {
        module: Module { group, artifact },
        version,
        parent,
        packaging: last_text(project, &["packaging"]),
        dependencies: dependencies(project, &["dependencies", "dependency"])?,
        managed: dependencies(project, &["dependencyManagement", "dependencies", "dependency"])?,
        properties: properties(project, &["properties"]),
        profiles: at(project, &["profiles", "profile"]).map(profile).collect::<Result<_, _>>()?,
        relocation: relocation(project),
    })
}

/// The `<distributionManagement><relocation>` of `project`, if it names any coordinate.
fn relocation(project: Node) -> Option<Relocation> {
    let field = |name| last_text(project, &["distributionManagement", "relocation", name]);
    let relocation =
        Relocation { group: field("groupId"), artifact: field("artifactId"), version: field("version") };
    (relocation != Relocation::default()).then_some(relocation)
}

/// The `<profile>` element `p`; refuses an activation `<property>` without `<name>`.
fn profile(p: Node) -> Result<Profile, String> {
    let os = |name| last_text(p, &["activation", "os", name]);
    let activation = Activation {
        properties: at(p, &["activation", "property"])
            .map(|prop| {
                let name = last_text(prop, &["name"]).ok_or("an activation property without name")?;
                Ok((name, last_text(prop, &["value"])))
            })
            .collect::<Result<_, String>>()?,
        os_arch: os("arch"),
        os_family: os("family"),
        os_name: os("name"),
        os_version: os("version"),
        jdk: last_text(p, &["activation", "jdk"]),
    };
    Ok(Profile {
        id: last_text(p, &["id"]).unwrap_or_default(),
        active_by_default: last_text(p, &["activation", "activeByDefault"]).and_then(|t| match &*t {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }),
        activation,
        dependencies: dependencies(p, &["dependencies", "dependency"])?,
        managed: dependencies(p, &["dependencyManagement", "dependencies", "dependency"])?,
        properties: properties(p, &["properties"]),
    })
}

/// The `<dependency>` elements at `path` under `n`.
fn dependencies(n: Node, path: &[&str]) -> Result<Vec<Dependency>, String> {
    at(n, path).map(dependency).collect()
}

/// The `<dependency>` element `d`; an exclusion's absent group or artifact is `*`.
fn dependency(d: Node) -> Result<Dependency, String> {
    let field = |name| last_text(d, &[name]).unwrap_or_default();
    let group = last_text(d, &["groupId"]).ok_or("a dependency without groupId")?;
    let artifact =
        last_text(d, &["artifactId"]).ok_or_else(|| format!("dependency {group} without artifactId"))?;
    let exclusions = at(d, &["exclusions", "exclusion"])
        .map(|e| Module {
            group: last_text(e, &["groupId"]).unwrap_or_else(|| "*".into()),
            artifact: last_text(e, &["artifactId"]).unwrap_or_else(|| "*".into()),
        })
        .collect();
    Ok(Dependency {
        module: Module { group, artifact },
        version: field("version"),
        scope: field("scope"),
        kind: field("type"),
        classifier: field("classifier"),
        optional: last_text(d, &["optional"]).map(|o| o == "true"),
        exclusions,
    })
}

/// The child elements of the elements at `path` under `n`, as name and untrimmed text.
fn properties(n: Node, path: &[&str]) -> Vec<(String, String)> {
    let children = at(n, path).flat_map(|p| p.children().filter(Node::is_element));
    children.map(|p| (p.tag_name().name().to_owned(), text(p))).collect()
}

/// Refuses coordinate part `value` if it holds `/` or `\`.
fn valid(name: &str, value: &str) -> Result<(), String> {
    match value.chars().find(|c| matches!(c, '/' | '\\')) {
        Some(c) => Err(format!("{name} {value} contains invalid '{c}' character")),
        None => Ok(()),
    }
}

/// The elements under `n` at element-name path `path`, in document order.
fn at<'a, 'i: 'a>(n: Node<'a, 'i>, path: &'a [&'a str]) -> Box<dyn Iterator<Item = Node<'a, 'i>> + 'a> {
    match path {
        [] => Box::new(std::iter::once(n)),
        [first, rest @ ..] => Box::new(
            n.children()
                .filter(move |c| c.is_element() && c.tag_name().name() == *first)
                .flat_map(move |c| at(c, rest)),
        ),
    }
}

/// The text, trimmed, of the last element at `path` under `n`.
fn last_text(n: Node, path: &[&str]) -> Option<String> {
    at(n, path).last().map(|c| text(c).trim_matches(|c| c <= ' ').to_owned())
}

/// The text of element `n` after its last child element.
fn text(n: Node) -> String {
    let after = n.children().collect::<Vec<_>>();
    let start = after.iter().rposition(Node::is_element).map_or(0, |i| i + 1);
    after[start..].iter().filter(|c| c.is_text()).filter_map(|c| c.text()).collect()
}
