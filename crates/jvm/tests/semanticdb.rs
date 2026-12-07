//! scivolo-jvm's SemanticDB files against dotty's, recorded by `just semanticdb-record`: the
//! fields both write so far.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The `TextDocument` fields compared: schema, uri, text, occurrences, language and md5.
const FIELDS: [u64; 6] = [1, 2, 3, OCCURRENCES, 10, 11];

/// The field number of `TextDocument.occurrences`.
const OCCURRENCES: u64 = 6;

/// The encoded field `SymbolOccurrence.role` of a definition.
const DEFINITION_ROLE: [u8; 2] = [3 << 3, 2];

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

/// Determines whether encoded field `occurrence` of a `TextDocument` defines its symbol.
fn is_definition(occurrence: &[u8]) -> bool {
    let mut at = 0;
    varint(occurrence, &mut at);
    varint(occurrence, &mut at);
    fields(&occurrence[at..]).iter().any(|(_, f)| *f == DEFINITION_ROLE)
}

/// Determines the fields of `FIELDS` of the one `TextDocument` of SemanticDB file `path`, of the
/// occurrences only the definitions.
fn document(path: &Path) -> Vec<(u64, Vec<u8>)> {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("reading {path:?}: {e}"));
    let docs = fields(&bytes);
    assert_eq!(docs.len(), 1, "{path:?}");
    let doc = docs[0].1;
    let mut at = 1;
    varint(doc, &mut at);
    let kept = fields(&doc[at..])
        .into_iter()
        .filter(|(n, f)| FIELDS.contains(n) && (*n != OCCURRENCES || is_definition(f)));
    kept.map(|(n, f)| (n, f.to_vec())).collect()
}

#[test]
fn semanticdb_headers_and_definitions_are_dotty_s() {
    let root = root();
    let out = root.join("tmp/jvm-test/semanticdb");
    let _ = std::fs::remove_dir_all(&out);
    let sources = [
        "tests/semanticdb/Hello.scala",
        "tests/semanticdb/with space/Ä#%[1].scala",
        "tests/semanticdb/Definitions.scala",
        "tests/semanticdb/Excluded.scala",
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
