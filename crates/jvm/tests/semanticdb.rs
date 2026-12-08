//! scivolo-jvm's SemanticDB files against dotty's, recorded by `just semanticdb-record`: the
//! fields both write so far.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The `TextDocument` fields compared: schema, uri, text, symbols, occurrences, diagnostics,
/// language, md5 and synthetics.
const FIELDS: [u64; 9] = [1, 2, 3, SYMBOLS, 6, 7, 10, 11, 12];

/// The `TextDocument` field of the symbol informations.
const SYMBOLS: u64 = 5;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// Reads the varint at `at` of `data`, moving `at` past it.
fn varint(data: &[u8], at: &mut usize) -> u64 {
    let (mut value, mut shift) = (0, 0);
    loop {
        let byte = data[*at];
        *at += 1;
        value |= u64::from(byte & 0x7f) << shift;
        shift += 7;
        if byte < 0x80 {
            return value;
        }
    }
}

/// Splits protobuf message `data` into its fields, each its number and its encoding.
fn fields(data: &[u8]) -> Vec<(u64, &[u8])> {
    let (mut out, mut at) = (Vec::new(), 0);
    while at < data.len() {
        let start = at;
        let tag = varint(data, &mut at);
        match tag & 7 {
            0 => _ = varint(data, &mut at),
            2 => at += varint(data, &mut at) as usize,
            other => panic!("wire type {other} at {start}"),
        }
        out.push((tag >> 3, &data[start..at]));
    }
    out
}

/// Determines the fields of `FIELDS` of the one `TextDocument` of SemanticDB file `path`.
fn document(path: &Path) -> Vec<(u64, Vec<u8>)> {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("reading {path:?}: {e}"));
    let docs = fields(&bytes);
    assert_eq!(docs.len(), 1, "{path:?}");
    let doc = docs[0].1;
    let mut at = 1;
    varint(doc, &mut at);
    let kept = fields(&doc[at..]).into_iter().filter(|(n, _)| FIELDS.contains(n));
    kept.map(|(n, f)| (n, f.to_vec())).collect()
}

#[test]
fn semanticdb_headers_symbols_occurrences_diagnostics_and_synthetics_are_dotty_s() {
    let root = root();
    let out = root.join("tmp/jvm-test/semanticdb");
    let _ = std::fs::remove_dir_all(&out);
    let sources = [
        "tests/semanticdb/Hello.scala",
        "tests/semanticdb/with space/Ä#%[1].scala",
        "tests/semanticdb/Definitions.scala",
        "tests/semanticdb/Excluded.scala",
        "tests/semanticdb/Symbols.scala",
        "tests/semanticdb/References.scala",
        "tests/semanticdb/Selections.scala",
        "tests/semanticdb/Imports.scala",
        "tests/semanticdb/EndMarkers.scala",
        "tests/semanticdb/Infos.scala",
        "tests/semanticdb/InfoProperties.scala",
        "tests/semanticdb/Types.scala",
        "tests/semanticdb/Signatures.scala",
        "tests/semanticdb/Proxies.scala",
        "tests/semanticdb/Synthetics.scala",
        "tests/semanticdb/InlineBodies.scala",
        "tests/semanticdb/BeanProperties.scala",
        "tests/semanticdb/MatchTypes.scala",
        "tests/semanticdb/SequenceWildcards.scala",
        "tests/semanticdb/Diagnostics.scala",
        "tests/semanticdb/LocalNames.scala",
        "tests/semanticdb/AbsentModules.scala",
    ];
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .current_dir(&root)
        .args(
            ["-Xsemanticdb", "-semanticdb-text", "-sourceroot", "."].map(|o| format!("--scalac-option={o}")),
        )
        .arg("-d")
        .arg(out.join("classes"))
        .arg(format!("--scalac-option=-semanticdb-target:{}", out.display()))
        .args(sources)
        .output()
        .expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    for source in sources {
        let file = format!("META-INF/semanticdb/{source}.semanticdb");
        let expected = document(&root.join("tests/semanticdb/expected").join(&file));
        assert_eq!(document(&out.join(&file)), expected, "{source}");
    }
}
