//! The macro VM's provider of NIR lowered from TASTy, and its cache.

use lower::{CACHE_SOURCE, Declared, TastyNir};
use std::io::Write;
use std::path::{Path, PathBuf};
use vm::MissingClasses;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The cache entry of `jar`, found by the jar path it records.
fn entry_of(jar: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(libs::cache_dir().join("tasty-nir")).ok()?;
    let recorded = |p: &PathBuf| std::fs::read_to_string(p.join(CACHE_SOURCE)).ok();
    entries.flatten().map(|e| e.path()).find(|p| recorded(p).as_deref() == Some(&*jar.to_string_lossy()))
}

/// The library jars and a directory of its own for test `name`; `None` if the jars are missing
/// outside CI.
fn setup(name: &str) -> Option<(Vec<PathBuf>, PathBuf)> {
    let library = typer::dump::library_jars(&root().join("ref/libs"));
    if !library[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return None;
    }
    let dir = root().join("tmp/tasty-nir-test").join(format!("{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a directory");
    Some((library, dir))
}

/// The provider of the NIR of `classes`, without a JDK or quirk.
fn provider(library: &[PathBuf], classes: &Path) -> TastyNir {
    TastyNir::new(library, &[classes.to_owned()], Declared::default())
}

/// Writes a jar into `dir` whose `broken/Broken.tasty` is not TASTy.
fn broken_jar(dir: &Path) -> PathBuf {
    let jar = dir.join("broken.jar");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&jar).expect("a jar"));
    zip.start_file("broken/Broken.tasty", zip::write::SimpleFileOptions::default()).expect("an entry");
    zip.write_all(b"not TASTy").expect("writing");
    zip.finish().expect("a jar");
    jar
}

#[test]
fn a_refused_class_looked_up_again_is_refused_again() {
    let Some((library, dir)) = setup("again") else { return };
    let jar = broken_jar(&dir);
    let mut world = vm::World::new(vm::Classpath::open(&[]).expect("a classpath"));
    world.set_missing(Box::new(provider(&library, &jar)));

    for top in ["broken.Broken$", "broken.Broken$", "broken.Broken"] {
        let g = world.top(top);
        assert!(world.defn(g).is_err());
        let refusals = world.take_missing_refusals();
        assert!(refusals.len() == 1 && refusals[0].contains("(broken.Broken)"), "{top}: {refusals:?}");
    }
    let _ = std::fs::remove_dir_all(entry_of(&jar).expect("a cache entry"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_lowered_file_is_marked_only_once_its_nir_files_are_written() {
    let Some((library, dir)) = setup("marked") else { return };
    let jar = dir.join("macros-jvm.jar");
    std::fs::copy(root().join("tests/macros/lib/macros-jvm.jar"), &jar).expect("copying the jar");
    let mut provider = provider(&library, &jar);
    assert_eq!(provider.nir("macrolib.Absent$"), None);
    let entry = entry_of(&jar).expect("a cache entry");
    std::fs::create_dir_all(entry.join("macrolib/Macros$.nir/blocked")).expect("a directory");

    assert!(provider.nir("macrolib.Macros$").is_some());
    let marked = entry.join("macrolib/Macros.lowered").exists();
    let _ = std::fs::remove_dir_all(&entry);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!marked);
}

#[test]
fn a_class_directory_is_lowered_without_a_cache_entry() {
    let Some((library, dir)) = setup("classdir") else { return };
    let classes = dir.join("classes");
    let jar = std::fs::File::open(root().join("tests/macros/lib/macros-jvm.jar")).expect("the jar");
    zip::ZipArchive::new(jar).and_then(|mut z| z.extract(&classes)).expect("extracting the jar");

    let mut provider = provider(&library, &classes);
    let lowered = provider.nir("macrolib.Macros$").is_some();
    let entry = entry_of(&classes);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(lowered, "{:?}", provider.take_refusals());
    assert_eq!(entry, None);
}

#[test]
fn refused_tasty_files_are_cached_as_refused() {
    let Some((library, dir)) = setup("refused") else { return };
    let jar = broken_jar(&dir);

    let mut provider = provider(&library, &jar);
    assert_eq!(provider.nir("broken.Broken$Inner$"), None);
    let refusals = provider.take_refusals();
    assert!(refusals.len() == 1 && refusals[0].contains("(broken.Broken)"), "{refusals:?}");
    assert_eq!(provider.refusal("broken.Broken$"), Some(refusals[0].clone()));
    assert_eq!(provider.nir("broken.Other$"), None);
    assert!(provider.take_refusals().is_empty());

    let entry = entry_of(&jar).expect("a cache entry");
    std::fs::write(entry.join("broken/Broken.refused"), "cached").expect("writing");
    let mut again = self::provider(&library, &jar);
    assert_eq!(again.nir("broken.Broken"), None);
    assert_eq!(again.take_refusals(), ["cached"]);
    let _ = std::fs::remove_dir_all(&entry);
    let _ = std::fs::remove_dir_all(&dir);
}
