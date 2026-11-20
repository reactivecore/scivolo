//! The macro VM's provider of NIR lowered from TASTy, and its cache.

use lower::{CACHE_SOURCE, TastyNir};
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

#[test]
fn refused_tasty_files_are_cached_as_refused() {
    let library = typer::dump::library_jars(&root().join("ref/libs"));
    if !library[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let dir = root().join("tmp/tasty-nir-test").join(std::process::id().to_string());
    std::fs::create_dir_all(&dir).expect("a directory");
    let jar = dir.join("broken.jar");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&jar).expect("a jar"));
    zip.start_file("broken/Broken.tasty", zip::write::SimpleFileOptions::default()).expect("an entry");
    zip.write_all(b"not TASTy").expect("writing");
    zip.finish().expect("a jar");

    let mut provider = TastyNir::new(&library, std::slice::from_ref(&jar));
    assert_eq!(provider.nir("broken.Broken$Inner$"), None);
    let refusals = provider.take_refusals();
    assert!(refusals.len() == 1 && refusals[0].contains("(broken.Broken)"), "{refusals:?}");
    assert_eq!(provider.refusal("broken.Broken$"), Some(refusals[0].clone()));
    assert_eq!(provider.nir("broken.Other$"), None);
    assert!(provider.take_refusals().is_empty());

    let entry = entry_of(&jar).expect("a cache entry");
    std::fs::write(entry.join("broken/Broken.refused"), "cached").expect("writing");
    let mut again = TastyNir::new(&library, std::slice::from_ref(&jar));
    assert_eq!(again.nir("broken.Broken"), None);
    assert_eq!(again.take_refusals(), ["cached"]);
    let _ = std::fs::remove_dir_all(&entry);
    let _ = std::fs::remove_dir_all(&dir);
}
