//! Resolution over the repository in tests/repo, against what `coursier fetch --no-default`
//! 2.1.27 lists for the same request (`just fetch-cmp -r file://. ARGS`).

use std::path::PathBuf;

use fetch::pom::{Coordinate, Module};
use fetch::repository::Repository;
use fetch::resolve::{Request, Root, resolve};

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
    let request = Request { roots, exclusions: exclusions.iter().map(|e| module(e)).collect() };
    let files = resolve(&[Repository::Local(repo())], &request)?;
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
fn refuses_missing_modules_files_and_ranges() {
    assert!(fetch(&["t:nope:1"], &[], &[]).unwrap_err().contains("t:nope:1: not found"));
    assert!(fetch(&["t:a:[1,2)"], &[], &[]).unwrap_err().contains("only fixed versions"));
    assert!(fetch(&["t:..:1"], &[], &[]).unwrap_err().contains("invalid path part `..`"));
    assert!(fetch(&["t:a:../../x"], &[], &[]).unwrap_err().contains("only fixed versions"));
}
