// Derived from Coursier 2.1.26 (Apache-2.0, see NOTICE); translated to Rust and changed:
//   modules/core/shared/src/main/scala/coursier/maven/MavenRepositoryInternal.scala (artifacts)
//   modules/core/shared/src/main/scala/coursier/maven/MavenAttributes.scala
//   modules/core/shared/src/main/scala/coursier/core/Resolution.scala (dependencyArtifacts0)

use std::collections::HashMap;
use std::path::PathBuf;

use super::lookup::Lookup;
use super::{Artifacts, Edge, Resolver};
use crate::pom::Module;
use crate::repository::file_path;
use crate::version::Version;

impl Resolver<'_> {
    /// Lists the `artifacts` of the `reached` dependencies at their `selected` versions, each
    /// once, from the repository of their POM; none for a relocated module. The default files of
    /// all come first, then the `-sources.jar`s, which are optional. Refuses a required file that
    /// is missing. Fetches them many at once. Ports Coursier's `dependencyArtifacts0` with the
    /// Maven repository's `artifacts`.
    pub fn files(
        &mut self,
        reached: &[Edge],
        selected: &HashMap<Module, Version>,
        artifacts: Artifacts,
    ) -> Result<Vec<PathBuf>, String> {
        let mut wanted_files: Vec<(usize, String, bool)> = Vec::new();
        let passes = [(artifacts.default, Pass::Default), (artifacts.sources, Pass::Sources)];
        for (_, pass) in passes.iter().filter(|(on, _)| *on) {
            for edge in reached {
                let version = selected[&edge.module].as_str();
                let index = self.project(&edge.module, version)?;
                let project = &self.projects[index];
                if project.relocated {
                    continue;
                }
                let artifact = &project.module.artifact;
                let files = match pass {
                    Pass::Default => {
                        let packaging = project.packaging.as_deref();
                        wanted(
                            artifact,
                            version,
                            &Ask { kind: &edge.kind, classifier: &edge.classifier, packaging },
                        )
                    }
                    Pass::Sources => {
                        vec![Wanted { name: format!("{artifact}-{version}-{SOURCES}.jar"), required: false }]
                    }
                };
                for w in files {
                    let path = file_path(&edge.module, version, &w.name)?;
                    wanted_files.push((project.repository, path, w.required));
                }
            }
        }

        let lookups =
            wanted_files.iter().map(|(r, path, _)| Lookup { repositories: vec![*r], path: path.clone() });
        self.prefetch(lookups.collect());
        let mut files: Vec<PathBuf> = Vec::new();
        for (repository, path, required) in wanted_files {
            match self.lookup(repository, &path)? {
                Some(file) if !files.contains(&file) => files.push(file),
                Some(_) => {}
                None if required => return Err(self.not_found(&path, &[repository])),
                None => {}
            }
        }
        Ok(files)
    }
}

/// The classifier of source jars.
const SOURCES: &str = "sources";

/// The files a pass over the dependencies lists: their own, or their sources.
enum Pass {
    Default,
    Sources,
}

/// The types whose files are fetched.
const FETCHED_TYPES: [&str; 9] =
    ["jar", "test-jar", "bundle", "maven-plugin", "eclipse-plugin", "hk2-jar", "orbit", "scala-jar", "klib"];

/// The types whose files end in `.jar`; any other type is its own extension.
const JAR_TYPES: [&str; 12] = [
    "jar",
    "bundle",
    "maven-plugin",
    "eclipse-plugin",
    "hk2-jar",
    "orbit",
    "scala-jar",
    "test-jar",
    "ejb",
    "ejb-client",
    "doc",
    "src",
];

/// A file of a module at a version: its name and whether it must exist.
#[derive(Debug, PartialEq, Eq)]
struct Wanted {
    pub name: String,
    pub required: bool,
}

/// What a dependency asks of a module: its `<type>` and `<classifier>`, and the module's POM
/// `<packaging>`.
struct Ask<'a> {
    pub kind: &'a str,
    pub classifier: &'a str,
    pub packaging: Option<&'a str>,
}

/// Returns the files of `artifact` at `version` for `ask`, as Coursier picks them. With a type
/// or classifier: `artifact-version[-classifier].ext`, required, if its type is fetched. Without:
/// the packaging's file, required, if fetched, and `artifact-version.jar`, optional.
fn wanted(artifact: &str, version: &str, ask: &Ask) -> Vec<Wanted> {
    let name = |classifier: &str, kind: &str| {
        let suffix = if classifier.is_empty() { String::new() } else { format!("-{classifier}") };
        format!("{artifact}-{version}{suffix}.{}", extension(kind))
    };
    if !ask.kind.is_empty() || !ask.classifier.is_empty() {
        let classifier =
            if ask.classifier.is_empty() { default_classifier(ask.kind) } else { ask.classifier };
        let kind = match (ask.kind, classifier) {
            ("", "tests") => "test-jar",
            ("", SOURCES) => "src",
            ("", "javadoc") => "doc",
            ("", _) => "jar",
            (k, _) => k,
        };
        let fetched = FETCHED_TYPES.contains(&kind);
        return Vec::from_iter(fetched.then(|| Wanted { name: name(classifier, kind), required: true }));
    }

    let jar = name("", "jar");
    let mut files = Vec::new();
    if let Some(packaging) = ask.packaging
        && FETCHED_TYPES.contains(&packaging)
    {
        files.push(Wanted { name: name(default_classifier(packaging), packaging), required: true });
    }
    let jar_type = match ask.packaging {
        Some(p) if extension(p) == "jar" => p,
        _ => "jar",
    };
    if FETCHED_TYPES.contains(&jar_type) && !files.iter().any(|f| f.name == jar) {
        files.push(Wanted { name: jar, required: false });
    }
    files
}

/// Returns the file extension of type `kind`.
fn extension(kind: &str) -> &str {
    if JAR_TYPES.contains(&kind) { "jar" } else { kind }
}

/// Returns the classifier of the files of type `kind`, as Coursier's `typeDefaultClassifier`.
fn default_classifier(kind: &str) -> &'static str {
    match kind {
        "test-jar" => "tests",
        "doc" => "javadoc",
        "src" => SOURCES,
        "ejb-client" => "client",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(kind: &str, classifier: &str, packaging: Option<&str>) -> Vec<(String, bool)> {
        let files = wanted("a", "1", &Ask { kind, classifier, packaging });
        files.into_iter().map(|w| (w.name, w.required)).collect()
    }

    #[test]
    fn picks_files_as_coursier() {
        assert_eq!(names("", "", None), [("a-1.jar".into(), false)]);
        assert_eq!(names("", "", Some("bundle")), [("a-1.jar".into(), true)]);
        assert_eq!(names("", "", Some("pom")), [("a-1.jar".into(), false)]);
        assert_eq!(names("", "", Some("ejb")), []);
        assert_eq!(names("", "", Some("klib")), [("a-1.klib".into(), true), ("a-1.jar".into(), false)]);
        assert_eq!(names("test-jar", "", None), [("a-1-tests.jar".into(), true)]);
        let test_jar = [("a-1-tests.jar".into(), true), ("a-1.jar".into(), false)];
        assert_eq!(names("", "", Some("test-jar")), test_jar);
        assert_eq!(names("", "natives", None), [("a-1-natives.jar".into(), true)]);
        assert_eq!(names("pom", "", None), []);
        assert_eq!(names("", "sources", None), []);
    }
}
