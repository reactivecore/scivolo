// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/core/shared/src/main/scala/coursier/maven/PomParser.scala

use roxmltree::{Document, Node, ParsingOptions};

use super::*;

/// Reads the POM in `text`; see [`Pom::parse`].
pub fn pom(text: &str) -> Result<Pom, String> {
    let options = ParsingOptions { allow_dtd: true, ..ParsingOptions::default() };
    let doc = Document::parse_with_options(text, options).map_err(|e| format!("not a POM: {e}"))?;
    let project = doc.root_element();
    if project.tag_name().name() != "project" {
        return Err("not a POM: no <project>".into());
    }

    let parent = match child(project, "parent") {
        Some(p) => parent_of(p)?,
        None => None,
    };
    let group = text_of(project, "groupId")
        .filter(|g| !g.is_empty())
        .or_else(|| parent.as_ref().map(|p| p.module.group.clone()))
        .ok_or("No organization found")?;
    let artifact = text_of(project, "artifactId").ok_or("No artifactId found")?;
    let version = text_of(project, "version")
        .filter(|v| !v.is_empty())
        .or_else(|| parent.as_ref().map(|p| p.version.clone()))
        .ok_or("No version found")?;
    valid("groupId", &group)?;
    valid("artifactId", &artifact)?;
    valid("version", &version)?;

    let management = child(project, "dependencyManagement");
    Ok(Pom {
        module: Module { group, artifact },
        version,
        parent,
        packaging: text_of(project, "packaging"),
        dependencies: dependencies(child(project, "dependencies"))?,
        managed: dependencies(management.and_then(|m| child(m, "dependencies")))?,
        properties: properties(child(project, "properties")),
        profiles: match child(project, "profiles") {
            Some(ps) => elements(ps, "profile").map(profile).collect::<Result<_, _>>()?,
            None => Vec::new(),
        },
        relocation: child(project, "distributionManagement").and_then(|d| child(d, "relocation")).map(|r| {
            Relocation {
                group: text_of(r, "groupId"),
                artifact: text_of(r, "artifactId"),
                version: text_of(r, "version"),
            }
        }),
    })
}

/// The `<parent>` in `p`: none without its group or artifact, as Coursier ignores such a parent.
fn parent_of(p: Node) -> Result<Option<Coordinate>, String> {
    let (Some(group), Some(artifact)) = (text_of(p, "groupId"), text_of(p, "artifactId")) else {
        return Ok(None);
    };
    if group.is_empty() {
        return Err("Parent organization missing".into());
    }
    let version = text_of(p, "version").filter(|v| !v.is_empty()).ok_or("No parent version found")?;
    valid("parent groupId", &group)?;
    valid("parent artifactId", &artifact)?;
    valid("parent version", &version)?;
    Ok(Some(Coordinate { module: Module { group, artifact }, version }))
}

/// The `<profile>` element `p`.
fn profile(p: Node) -> Result<Profile, String> {
    let activation = child(p, "activation");
    let os = activation.and_then(|a| child(a, "os"));
    let os_field = |name| os.and_then(|o| text_of(o, name));
    let management = child(p, "dependencyManagement");
    Ok(Profile {
        id: text_of(p, "id").unwrap_or_default(),
        active_by_default: activation.and_then(|a| text_of(a, "activeByDefault")).and_then(|t| match &*t {
            "true" => Some(true),
            "false" => Some(false),
            _ => None,
        }),
        activation: Activation {
            properties: activation
                .into_iter()
                .flat_map(|a| elements(a, "property"))
                .filter_map(|prop| Some((text_of(prop, "name")?, text_of(prop, "value"))))
                .collect(),
            os_arch: os_field("arch"),
            os_family: os_field("family"),
            os_name: os_field("name"),
            os_version: os_field("version"),
            jdk: activation.and_then(|a| text_of(a, "jdk")),
        },
        dependencies: dependencies(child(p, "dependencies"))?,
        managed: dependencies(management.and_then(|m| child(m, "dependencies")))?,
        properties: properties(child(p, "properties")),
    })
}

/// The `<dependency>` elements in `deps`.
fn dependencies(deps: Option<Node>) -> Result<Vec<Dependency>, String> {
    deps.into_iter().flat_map(|d| elements(d, "dependency")).map(dependency).collect()
}

/// The `<dependency>` element `d`; an exclusion's absent group or artifact is `*`.
fn dependency(d: Node) -> Result<Dependency, String> {
    let field = |name| text_of(d, name).unwrap_or_default();
    let group = text_of(d, "groupId").ok_or("a dependency without groupId")?;
    let artifact =
        text_of(d, "artifactId").ok_or_else(|| format!("dependency {group} without artifactId"))?;
    let exclusions = child(d, "exclusions")
        .into_iter()
        .flat_map(|es| elements(es, "exclusion"))
        .map(|e| Module {
            group: text_of(e, "groupId").unwrap_or_else(|| "*".into()),
            artifact: text_of(e, "artifactId").unwrap_or_else(|| "*".into()),
        })
        .collect();
    Ok(Dependency {
        module: Module { group, artifact },
        version: field("version"),
        scope: field("scope"),
        kind: field("type"),
        classifier: field("classifier"),
        optional: text_of(d, "optional").map(|o| o == "true"),
        exclusions,
    })
}

/// The child elements of `<properties>` element `props` as name and untrimmed text.
fn properties(props: Option<Node>) -> Vec<(String, String)> {
    let children = props.into_iter().flat_map(|p| p.children().filter(Node::is_element));
    children.map(|p| (p.tag_name().name().to_owned(), text(p))).collect()
}

/// Refuses coordinate part `value` if it holds `/` or `\`.
fn valid(name: &str, value: &str) -> Result<(), String> {
    match value.chars().find(|c| matches!(c, '/' | '\\')) {
        Some(c) => Err(format!("{name} {value} contains invalid '{c}' character")),
        None => Ok(()),
    }
}

/// The child elements of `n` named `name`.
fn elements<'a, 'i>(n: Node<'a, 'i>, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    n.children().filter(move |c| c.is_element() && c.tag_name().name() == name)
}

/// The last child element of `n` named `name`, as a later one overrides an earlier one.
fn child<'a, 'i>(n: Node<'a, 'i>, name: &'static str) -> Option<Node<'a, 'i>> {
    elements(n, name).last()
}

/// The trimmed text of the last child element of `n` named `name`.
fn text_of(n: Node, name: &'static str) -> Option<String> {
    child(n, name).map(|c| text(c).trim().to_owned())
}

/// The text directly in element `n`.
fn text(n: Node) -> String {
    n.children().filter_map(|c| c.text()).collect()
}
