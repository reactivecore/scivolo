//! Reads Scala Native's library `.nir` files and writes them back: the bytes must equal the
//! original.

use nir::encode::Writer;
use nir::{Caches, Global, GlobalId, Pool, Reader, show};
use std::fs::File;
use std::io::Read;
use std::path::Path;

/// The Scala Native library jars that `just fetch-libs` puts into `ref/libs`.
const JARS: [&str; 9] = [
    "auxlib_native0.5_3-0.5.13.jar",
    "clib_native0.5_3-0.5.13.jar",
    "javalib_native0.5_3-0.5.13.jar",
    "junit-runtime_native0.5_3-0.5.13.jar",
    "nativelib_native0.5_3-0.5.13.jar",
    "posixlib_native0.5_3-0.5.13.jar",
    "scalalib_native0.5_3-3.9.0%2B0.5.13.jar",
    "test-interface_native0.5_3-0.5.13.jar",
    "windowslib_native0.5_3-0.5.13.jar",
];

/// The files in which Scala Native writes two equal byte strings and their constants, the writer
/// one of each: its definitions are the same.
const REPEATED_CONSTANTS: [&str; 3] = [
    "java/lang/impl/SimpleLogger.nir",
    "scala/scalanative/runtime/SymbolFormatter$.nir",
    "scala/scalanative/unsafe/package$.nir",
];

/// Number of failures listed in a panic message.
const SHOWN_FAILURES: usize = 10;

/// A decoded file written back.
struct Rewritten {
    /// The definitions read, as text with their debug information.
    text: Vec<String>,
    bytes: Vec<u8>,
}

fn rewrite(bytes: &[u8], with_text: bool) -> Result<Rewritten, String> {
    let (mut caches, mut pool) = (Caches::default(), Pool::default());
    let mut reader = Reader::new(bytes, &mut caches, &mut pool).map_err(|e| format!("read: {e:?}"))?;
    let entry_points = reader.prelude.has_entry_points;
    let defns = reader.all().map_err(|e| format!("read: {e:?}"))?;

    let none = GlobalId(pool.globals.intern(Global::None));
    let shown = if with_text { &defns[..] } else { &[] };
    let text = shown.iter().map(|d| show::defn_with_debug_info(&pool, d)).collect();
    Ok(Rewritten { text, bytes: Writer::new(&pool).file(&defns, none, entry_points) })
}

/// Checks that `bytes` of file `name` read and written back give `bytes` again, for one with
/// repeated constants fewer bytes of the same definitions.
fn check(name: &str, bytes: &[u8]) -> Result<(), String> {
    let repeated = REPEATED_CONSTANTS.contains(&name);
    let first = rewrite(bytes, repeated)?;
    if repeated {
        let again = rewrite(&first.bytes, true)?;
        return match first.bytes.len() < bytes.len() && again.text == first.text {
            true => Ok(()),
            false => Err("not fewer bytes of the same definitions".into()),
        };
    }
    if first.bytes == bytes {
        return Ok(());
    }
    let differ = first.bytes.iter().zip(bytes).position(|(x, y)| x != y);
    let at = differ.unwrap_or(first.bytes.len().min(bytes.len()));
    Err(format!("written bytes ({} of {}) differ at {at}", first.bytes.len(), bytes.len()))
}

/// Checks the `.nir` files of jar `name` and returns those that do not round-trip.
fn check_jar(name: &str) -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ref/libs").join(name);
    let file = File::open(&path).unwrap_or_else(|e| panic!("{}: {e}; run `just fetch-libs`", path.display()));
    let mut zip = zip::ZipArchive::new(file).expect("readable jar");
    let mut count = 0;
    let mut failures = Vec::new();
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).expect("jar entry");
        let entry_name = entry.name().expect("entry name").into_owned();
        if !entry_name.ends_with(".nir") {
            continue;
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).expect("readable entry");
        count += 1;
        if let Err(e) = check(&entry_name, &bytes) {
            failures.push(format!("{name}!{entry_name}: {e}"));
        }
    }
    println!("{name}: {count} .nir files, {} failures", failures.len());
    assert!(count > 0, "{name} has no .nir files");
    failures
}

#[test]
fn scala_native_libraries_round_trip() {
    let failures: Vec<String> = std::thread::scope(|s| {
        let jars = JARS.map(|jar| s.spawn(move || check_jar(jar)));
        jars.into_iter().flat_map(|jar| jar.join().expect("checked jar")).collect()
    });
    assert!(
        failures.is_empty(),
        "{} files do not round-trip; the first:\n{}",
        failures.len(),
        failures[..failures.len().min(SHOWN_FAILURES)].join("\n")
    );
}
