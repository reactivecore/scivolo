//! The TASTy scivolo-js writes for export forwarders of native JS members.

use std::path::Path;
use std::process::Command;

/// The program whose classes export members of a native JS trait.
const PROGRAM: &str = "tests/js/exportnativemembers/exportnativemembers.scala";

/// The output directory, from the repository root.
const OUT: &str = "tmp/js-test/export-tasty";

/// Tells whether `bytes` contains `part`.
fn contains(bytes: &[u8], part: &str) -> bool {
    bytes.windows(part.len()).any(|w| w == part.as_bytes())
}

#[test]
fn export_forwarders_are_pickled_without_their_js_annotations() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let _ = std::fs::remove_dir_all(root.join(OUT));
    let run = Command::new(env!("CARGO_BIN_EXE_scivolo-js"))
        .current_dir(&root)
        .args(["-d", OUT, PROGRAM])
        .output()
        .expect("scivolo-js runs");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));

    let tasty =
        |class: &str| std::fs::read(root.join(OUT).join(format!("{class}.tasty"))).expect("a TASTy file");
    let target = tasty("ExportedBag");
    assert!(contains(&target, "realName") && contains(&target, "JSBracketAccess"));
    for holder in ["ScalaBagHolder", "JsBagHolder"] {
        let forwarders = tasty(holder);
        assert!(!contains(&forwarders, "realName"), "{holder} keeps @JSName");
        assert!(!contains(&forwarders, "JSBracketAccess"), "{holder} keeps @JSBracketAccess");
    }
}
