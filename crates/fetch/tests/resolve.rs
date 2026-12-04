//! Resolution over the repository in tests/repo, against what `coursier fetch --no-default`
//! 2.1.27 lists for the same request (`just fetch-cmp -r file://. ARGS`).

use std::path::PathBuf;

use fetch::pom::{Coordinate, Module};
use fetch::repository::{Cache, Repository};
use fetch::resolve::{Artifacts, Request, Root, resolve};

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/repo")
}

fn module(text: &str) -> Module {
    let (group, artifact) = text.split_once(':').unwrap();
    Module { group: group.into(), artifact: artifact.into() }
}

fn root(text: &str, transitive: bool) -> Root {
    let (module_text, version) = text.rsplit_once(':').unwrap();
    Root { coordinate: Coordinate { module: module(module_text), version: version.into() }, transitive }
}

/// The files listed for `roots`, `intransitive` and `exclusions`, by their path in the repository.
fn fetch(roots: &[&str], intransitive: &[&str], exclusions: &[&str]) -> Result<Vec<String>, String> {
    let roots =
        roots.iter().map(|r| root(r, true)).chain(intransitive.iter().map(|r| root(r, false))).collect();
    fetch_artifacts(roots, exclusions, Artifacts::default())
}

/// The files listed for `roots` with `exclusions`, `artifacts` of each, by their path in the
/// repository.
fn fetch_artifacts(
    roots: Vec<Root>,
    exclusions: &[&str],
    artifacts: Artifacts,
) -> Result<Vec<String>, String> {
    let request = Request { roots, exclusions: exclusions.iter().map(|e| module(e)).collect(), artifacts };
    let cache = Cache { dir: PathBuf::from("unused"), offline: true };
    let files = resolve(&[Repository::Local(repo())], &cache, &request)?;
    Ok(files.iter().map(|f| f.strip_prefix(repo()).unwrap().to_string_lossy().into_owned()).collect())
}

#[test]
fn carries_dependency_management_down_and_takes_the_highest_version() {
    let both_paths = ["t/a/1/a-1.jar", "t/b2/1/b2-1.jar", "t/g/1/g-1.jar", "t/f/1/f-1.jar", "t/e/1/e-1.jar"];
    assert_eq!(
        fetch(&["t:root:1"], &[], &[]).unwrap(),
        [&both_paths[..], &["t/h/1/h-1.jar", "t/d/1/d-1.jar"]].concat()
    );
    let managed = [
        "t/a/1/a-1.jar",
        "t/g/1/g-1.jar",
        "t/f/1/f-1.jar",
        "t/e/1/e-1.jar",
        "t/b2/1/b2-1.jar",
        "t/h/1/h-1.jar",
    ];
    assert_eq!(fetch(&["t:root:2"], &[], &[]).unwrap(), [&managed[..], &["t/d/0.5/d-0.5.jar"]].concat());
    let excluded = ["t/a/1/a-1.jar", "t/g/1/g-1.jar", "t/f/1/f-1.jar", "t/e/1/e-1.jar", "t/h/1/h-1.jar"];
    assert_eq!(fetch(&["t:root:1"], &[], &["t:b2"]).unwrap(), excluded);
}

#[test]
fn imports_boms_relocates_and_picks_scopes_types_and_classifiers() {
    let expected = [
        "t/usesbom/1/usesbom-1.jar",
        "t/m/2/m-2.jar",
        "t/cls/1/cls-1-natives.jar",
        "t/cls/1/cls-1-tests.jar",
        "t/y/1/y-1.jar",
        "t/new/1/new-1.jar",
    ];
    assert_eq!(fetch(&["t:usesbom:1"], &[], &[]).unwrap(), expected);
}

#[test]
fn leaves_a_module_out_only_when_every_path_excludes_it() {
    let expected = [
        "t/paths/1/paths-1.jar",
        "t/p1/1/p1-1.jar",
        "t/p2/1/p2-1.jar",
        "t/m/2/m-2.jar",
        "t/z/1/z-1.jar",
        "t/x/1/x-1.jar",
        "t/y/1/y-1.jar",
    ];
    assert_eq!(fetch(&["t:paths:1"], &[], &[]).unwrap(), expected);
    let intransitive = [
        "t/paths/1/paths-1.jar",
        "t/m/2/m-2.jar",
        "t/p1/1/p1-1.jar",
        "t/p2/1/p2-1.jar",
        "t/z/1/z-1.jar",
        "t/y/1/y-1.jar",
    ];
    assert_eq!(fetch(&["t:paths:1"], &["t:m:1"], &["t:x"]).unwrap(), intransitive);
}

#[test]
fn selects_versions_through_each_override_a_module_is_reached_with() {
    assert_eq!(fetch(&["q:t1:1"], &[], &[]).unwrap(), ["q/d/2/d-2.jar"]);
}

#[test]
fn keeps_scope_default_and_fetches_the_tests_file_of_a_test_jar() {
    assert_eq!(fetch(&["q:t2:1"], &[], &[]).unwrap(), ["q/d/1/d-1.jar"]);
    assert_eq!(fetch(&["q:t7:1"], &[], &[]).unwrap(), ["q/tj/1/tj-1-tests.jar", "q/tj/1/tj-1.jar"]);
}

#[test]
fn substitutes_properties_in_the_order_coursier_does() {
    assert_eq!(fetch(&["q:t3:1"], &[], &[]).unwrap(), ["q/d/1/d-1.jar"], "managed key with a property");
    assert_eq!(fetch(&["q:t4:1"], &[], &[]).unwrap(), ["q/d/1/d-1.jar"], "activation by grandparent");
    assert_eq!(fetch(&["q:t8:1"], &[], &[]).unwrap(), ["q/d/2/d-2.jar"], "override resolved below");
    assert_eq!(fetch(&["q:t9:1"], &[], &[]).unwrap(), ["q/d/1/d-1.jar"], "doubling properties");
}

#[test]
fn lists_sources_jars_where_they_exist() {
    let sources = |default| {
        let roots = vec![root("q:t1:1", true), root("q:t2:1", false)];
        fetch_artifacts(roots, &[], Artifacts { default, sources: true }).unwrap()
    };
    assert_eq!(sources(false), ["q/d/2/d-2-sources.jar"]);
    assert_eq!(sources(true), ["q/d/2/d-2.jar", "q/d/2/d-2-sources.jar"]);
}

#[test]
fn refuses_versions_that_do_not_settle() {
    assert!(fetch(&["q:t5:1"], &[], &[]).unwrap_err().contains("did not settle"));
}

#[test]
fn refuses_missing_modules_files_and_ranges() {
    assert!(fetch(&["t:nope:1"], &[], &[]).unwrap_err().contains("t:nope:1: not found"));
    assert!(fetch(&["t:a:[1,2)"], &[], &[]).unwrap_err().contains("only fixed versions"));
    assert!(fetch(&["t:..:1"], &[], &[]).unwrap_err().contains("invalid path part `..`"));
    assert!(fetch(&["t:a:../../x"], &[], &[]).unwrap_err().contains("only fixed versions"));
}
