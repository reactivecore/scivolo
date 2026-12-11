//! scivolo-jvm's SemanticDB files against dotty's, recorded by `just semanticdb-record`.

use std::path::{Path, PathBuf};
use std::process::Command;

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

/// Determines the fields of the one `TextDocument` of SemanticDB file `path`.
fn document(path: &Path) -> Vec<(u64, Vec<u8>)> {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("reading {path:?}: {e}"));
    let docs = fields(&bytes);
    assert_eq!(docs.len(), 1, "{path:?}");
    let doc = docs[0].1;
    let mut at = 1;
    varint(doc, &mut at);
    fields(&doc[at..]).into_iter().map(|(n, f)| (n, f.to_vec())).collect()
}

#[test]
fn semanticdb_files_are_dotty_s() {
    let root = root();
    let out = root.join("tmp/jvm-test/semanticdb");
    let _ = std::fs::remove_dir_all(&out);
    let sources = testprograms::semanticdb_sources();
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .current_dir(&root)
        .args(
            ["-Xsemanticdb", "-semanticdb-text", "-sourceroot", "."].map(|o| format!("--scalac-option={o}")),
        )
        .arg("-d")
        .arg(out.join("classes"))
        .arg(format!("--scalac-option=-semanticdb-target:{}", out.display()))
        .args(&sources)
        .output()
        .expect("running scivolo-jvm");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    for source in &sources {
        let file = format!("META-INF/semanticdb/{source}.semanticdb");
        let expected = document(&root.join("tests/semanticdb/expected").join(&file));
        assert_eq!(document(&out.join(&file)), expected, "{source}");
    }
}

#[test]
fn files_left_out_get_no_semanticdb_file() {
    let root = root();
    let out = root.join("tmp/jvm-test/semanticdb-left-out");
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).unwrap();
    let broken = out.join("Broken.scala");
    std::fs::write(&broken, "object Broken:\n  val x: Int = \"s\"\n").unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-jvm"))
        .current_dir(&root)
        .args(["--leave-out-refused", "--scalac-option=-Xsemanticdb"])
        .arg("-d")
        .arg(out.join("classes"))
        .arg("tests/semanticdb/Hello.scala")
        .arg(&broken)
        .output()
        .expect("running scivolo-jvm");
    let semanticdb = out.join("classes/META-INF/semanticdb");
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(semanticdb.join("tests/semanticdb/Hello.scala.semanticdb").is_file(), "{stderr}");
    let broken = semanticdb.join("tmp/jvm-test/semanticdb-left-out/Broken.scala.semanticdb");
    assert!(!broken.exists(), "{stderr}");
}
