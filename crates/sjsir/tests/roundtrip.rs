//! Reads Scala.js's own `.sjsir` files, writes them back and re-hashes their members: the bytes
//! must equal the original.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use sjsir::{
    ClassDef, JsMethodPropDef, TopLevelExportKind, Version, deserialize, hash_js_constructor_def,
    hash_js_method_def, hash_js_property_def, hash_method_def, serialize,
};

/// The Scala.js library jars of IR 1.22, `IR_VERSION`, that `just fetch-libs` puts into
/// `ref/libs`.
const JARS: [&str; 3] =
    ["scalajs-javalib-1.22.0.jar", "scalajs-scalalib_2.13-3.9.0.jar", "scalajs-library_2.13-1.22.0.jar"];

/// Number of failures listed in a panic message.
const SHOWN_FAILURES: usize = 10;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Clears and recomputes every hash version; unversioned members stay unversioned.
fn rehash(class: &mut ClassDef) -> Result<(), sjsir::Error> {
    fn clear(v: &mut Version) -> bool {
        std::mem::take(v).is_hash()
    }
    for m in &mut class.methods {
        if clear(&mut m.version) {
            hash_method_def(m)?;
        }
    }
    if let Some(c) = &mut class.js_constructor
        && clear(&mut c.version)
    {
        hash_js_constructor_def(c)?;
    }
    for member in &mut class.js_method_props {
        match member {
            JsMethodPropDef::Method(m) => {
                if clear(&mut m.version) {
                    hash_js_method_def(m)?;
                }
            }
            JsMethodPropDef::Property(p) => {
                if clear(&mut p.version) {
                    hash_js_property_def(p)?;
                }
            }
        }
    }
    for export in &mut class.top_level_export_defs {
        if let TopLevelExportKind::Method(m) = &mut export.kind
            && clear(&mut m.version)
        {
            hash_js_method_def(m)?;
        }
    }
    Ok(())
}

/// Checks that `bytes` read, written back, and re-hashed and written give `bytes` again.
fn check(bytes: &[u8]) -> Result<(), String> {
    let mut class = deserialize(bytes).map_err(|e| format!("read: {e}"))?;
    let written = serialize(&class).map_err(|e| format!("write: {e}"))?;
    if written != bytes {
        return Err(format!("written bytes differ at {}", first_difference(&written, bytes)));
    }
    rehash(&mut class).map_err(|e| format!("hash: {e}"))?;
    let rehashed = serialize(&class).map_err(|e| format!("write: {e}"))?;
    if rehashed != bytes {
        return Err(format!("re-hashed bytes differ at {}", first_difference(&rehashed, bytes)));
    }
    Ok(())
}

fn first_difference(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()))
}

fn check_jar(name: &str) -> (usize, Vec<String>) {
    let path = repo().join("ref/libs").join(name);
    let file = File::open(&path).unwrap_or_else(|e| panic!("{}: {e}; run `just fetch-libs`", path.display()));
    let mut zip = zip::ZipArchive::new(file).expect("readable jar");
    let mut count = 0;
    let mut failures = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("jar entry");
        let entry_name = entry.name().expect("entry name").into_owned();
        if !entry_name.ends_with(".sjsir") {
            continue;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).expect("readable entry");
        count += 1;
        if let Err(e) = check(&bytes) {
            failures.push(format!("{name}!{entry_name}: {e}"));
        }
    }
    (count, failures)
}

#[test]
fn scala_js_libraries_round_trip() {
    let mut failures = Vec::new();
    for jar in JARS {
        let (count, jar_failures) = check_jar(jar);
        println!("{jar}: {count} .sjsir files, {} failures", jar_failures.len());
        assert!(count > 0, "{jar} has no .sjsir files");
        failures.extend(jar_failures);
    }
    assert!(
        failures.is_empty(),
        "{} files do not round-trip; the first:\n{}",
        failures.len(),
        failures[..failures.len().min(SHOWN_FAILURES)].join("\n")
    );
}

/// Returns the `.sjsir` files in `dir`.
fn sjsir_files(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let paths = entries.map(|e| e.expect("directory entry").path());
    paths.filter(|p| p.extension().is_some_and(|x| x == "sjsir")).collect()
}

#[test]
fn dotty_output_round_trips() {
    let mut files = sjsir_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"));
    assert_eq!(files.len(), 3, "the fixtures of sjsir_hello.scala");
    let programs = std::fs::read_dir(repo().join("tests/js")).into_iter().flatten();
    for program in programs {
        let dir = program.expect("directory entry").path().join("sjsir");
        if dir.is_dir() {
            files.extend(sjsir_files(&dir));
        }
    }
    for path in &files {
        let bytes = std::fs::read(path).expect("readable file");
        check(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    }
    println!("dotty output: {} .sjsir files", files.len());
}

#[test]
fn other_ir_versions_are_refused() {
    let path = repo().join("tests/js/hello/sjsir/Hello.sjsir");
    let mut bytes = std::fs::read(path).expect("readable file");
    bytes[8] = b'1';
    let err = deserialize(&bytes).expect_err("IR 1.12 is refused");
    assert_eq!(err, sjsir::Error::UnsupportedVersion("1.12".into()));
}
