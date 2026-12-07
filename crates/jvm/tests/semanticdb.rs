//! scivolo-jvm's SemanticDB files against dotty's, recorded by `just semanticdb-record`: the
//! fields both write so far, the signatures where scivolo-jvm writes one.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The `TextDocument` fields compared: schema, uri, text, symbols, occurrences, language and md5.
const FIELDS: [u64; 7] = [1, 2, 3, SYMBOLS, 6, 10, 11];

/// The `TextDocument` field of the symbol informations.
const SYMBOLS: u64 = 5;

/// The `SymbolInformation` field of the signature, compared where scivolo-jvm writes one.
const SIGNATURE: u64 = 17;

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
/// symbol informations without those of `FAKE_SYMBOLS`, with a signature only if `signed` tells
/// for the encoded field of their symbol.
fn document(path: &Path, signed: &dyn Fn(&[u8]) -> bool) -> Vec<(u64, Vec<u8>)> {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("reading {path:?}: {e}"));
    let docs = fields(&bytes);
    assert_eq!(docs.len(), 1, "{path:?}");
    let doc = docs[0].1;
    let mut at = 1;
    varint(doc, &mut at);
    let kept = fields(&doc[at..]).into_iter().filter(|(n, _)| FIELDS.contains(n));
    kept.filter_map(|(n, f)| Some((n, if n == SYMBOLS { info(f, signed)? } else { f.to_vec() }))).collect()
}

/// Splits encoded `SymbolInformation` field `info` into its fields.
fn info_fields(info: &[u8]) -> Vec<(u64, &[u8])> {
    let mut at = 1;
    varint(info, &mut at);
    fields(&info[at..])
}

/// Determines the fields of encoded `SymbolInformation` field `info`, its signature only if
/// `signed` tells for its symbol; none for one of `FAKE_SYMBOLS`.
fn info(info: &[u8], signed: &dyn Fn(&[u8]) -> bool) -> Option<Vec<u8>> {
    let all = info_fields(info);
    let symbol = all[0].1;
    if FAKE_SYMBOLS.iter().any(|s| symbol.ends_with(s.as_bytes())) {
        return None;
    }
    let kept = all.iter().filter(|(n, _)| *n != SIGNATURE || signed(symbol));
    Some(kept.flat_map(|(_, f)| f.iter().copied()).collect())
}

/// Determines the encoded symbol fields of the symbol informations with a signature in
/// SemanticDB file `path`.
fn signed_symbols(path: &Path) -> Vec<Vec<u8>> {
    let infos = document(path, &|_| true).into_iter().filter(|(n, _)| *n == SYMBOLS);
    let signed = infos.map(|(_, f)| fields(&f).iter().map(|&(n, x)| (n, x.to_vec())).collect::<Vec<_>>());
    signed.filter(|fs| fs.iter().any(|(n, _)| *n == SIGNATURE)).map(|fs| fs[0].1.clone()).collect()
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
        "tests/semanticdb/Types.scala",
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
        let signed = signed_symbols(&out.join(&file));
        let signed = |symbol: &[u8]| signed.iter().any(|s| s == symbol);
        let expected = document(&root.join("tests/semanticdb/expected").join(&file), &signed);
        assert_eq!(document(&out.join(&file), &signed), expected, "{source}");
    }
}
