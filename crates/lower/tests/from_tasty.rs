//! NIR lowered from the TASTy files of `tests/macros/lib/macros.jar` against the Scala Native NIR
//! the jar holds for the same sources.

mod nir_text;

use lower::FromTasty;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use tasty::Universe;

/// The NIR files lowered from TASTy that differ from Scala Native's, each with why the
/// difference is accepted.
const ACCEPTED: &[(&str, &str)] = &[];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The NIR files of jar `jar` by top-level name, e.g. `a.B$`.
fn jar_nir(jar: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(jar).unwrap()).unwrap();
    let names: Vec<String> = zip.file_names().map(|n| n.unwrap().into_owned()).collect();
    let mut out = BTreeMap::new();
    for name in names {
        let Some(top) = name.strip_suffix(".nir") else { continue };
        let mut bytes = Vec::new();
        zip.by_name(&name).unwrap().read_to_end(&mut bytes).unwrap();
        out.insert(top.replace('/', "."), bytes);
    }
    out
}

#[test]
fn macro_library_lowers_from_tasty_as_scala_native_compiles_it() {
    let mut jars = typer::dump::library_jars(&root().join("ref/libs"));
    if !jars[0].exists() && std::env::var_os("CI").is_none() {
        eprintln!("skipped: the library jars are not in ref/libs");
        return;
    }
    let jar = root().join("tests/macros/lib/macros.jar");
    let index = jars.len();
    jars.push(jar.clone());
    let theirs = jar_nir(&jar);
    let mut open = || Universe::open(&jars).unwrap();
    let paths = open().tasty_paths(index);
    let mut failures = Vec::new();
    for path in paths {
        let top = path.strip_suffix(".tasty").unwrap().replace('/', ".");
        let files = match FromTasty::new(&mut open).compile(&top) {
            Ok(files) => files,
            Err(refusal) => {
                failures.push(format!("{top}: refused: {}", refusal.what));
                continue;
            }
        };
        let of_file = |name: &&String| **name == top || name.starts_with(&format!("{top}$"));
        let expected: Vec<&String> = theirs.keys().filter(of_file).collect();
        let mut ours: Vec<&String> = files.iter().map(|f| &f.name).collect();
        ours.sort();
        if ours != expected {
            failures.push(format!("{top}: files {ours:?}, Scala Native {expected:?}"));
        }
        for f in files.iter().filter(|f| !ACCEPTED.iter().any(|(name, _)| *name == f.name)) {
            let Some(reference) = theirs.get(&f.name) else { continue };
            if let Some(d) = nir_text::difference(&f.bytes, reference) {
                failures.push(format!("{}: {}", f.name, d.split("\n\nours:").next().unwrap_or(&d)));
            }
        }
    }
    assert!(failures.is_empty(), "{} failures:\n{}", failures.len(), failures.join("\n\n"));
}
