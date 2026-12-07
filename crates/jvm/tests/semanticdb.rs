//! scivolo-jvm's SemanticDB files against dotty's, recorded by `just semanticdb-record`: the
//! fields both write so far.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The `TextDocument` fields compared: schema, uri, text, symbols, occurrences, language and md5.
const FIELDS: [u64; 7] = [1, 2, 3, SYMBOLS, 6, 10, 11];

/// The `TextDocument` field of the symbol informations.
const SYMBOLS: u64 = 5;

/// The `SymbolInformation` fields not compared: annotations and signature.
const TYPED_INFO_FIELDS: [u64; 2] = [13, 17];

/// The symbols dotty's signatures add without a symbol of the compiler (fake symbols), not
/// compared.
const FAKE_SYMBOLS: [&str; 3] =
    ["/Definitions$package.RichInt().(i)", "/Conversions.Rich().(x)", "/Functor#[F][X]"];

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

/// Determines the fields of `FIELDS` of the one `TextDocument` of SemanticDB file `path`, its
/// symbol informations without `TYPED_INFO_FIELDS` and without those of `FAKE_SYMBOLS`.
fn document(path: &Path) -> Vec<(u64, Vec<u8>)> {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("reading {path:?}: {e}"));
    let docs = fields(&bytes);
    assert_eq!(docs.len(), 1, "{path:?}");
    let doc = docs[0].1;
    let mut at = 1;
    varint(doc, &mut at);
    let kept = fields(&doc[at..]).into_iter().filter(|(n, _)| FIELDS.contains(n));
    kept.filter_map(|(n, f)| Some((n, if n == SYMBOLS { untyped_info(f)? } else { f.to_vec() }))).collect()
}

/// Determines the fields of encoded `SymbolInformation` field `info` but `TYPED_INFO_FIELDS`, none
/// for one of `FAKE_SYMBOLS`.
fn untyped_info(info: &[u8]) -> Option<Vec<u8>> {
    let mut at = 1;
    varint(info, &mut at);
    let kept = fields(&info[at..]).into_iter().filter(|(n, _)| !TYPED_INFO_FIELDS.contains(n));
    let body: Vec<u8> = kept.flat_map(|(_, f)| f.iter().copied()).collect();
    let (_, symbol) = fields(&body)[0];
    if FAKE_SYMBOLS.iter().any(|s| symbol.ends_with(s.as_bytes())) {
        return None;
    }
    Some(body)
}

#[test]
fn semanticdb_headers_symbols_and_occurrences_are_dotty_s() {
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
